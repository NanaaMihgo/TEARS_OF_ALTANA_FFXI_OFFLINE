//! re882: the owned fishing routines on an original-clip body and the rod
//! in its hands ([`asset_cache::fishing_motions`], `FFXI_FISHING_MOTIONS`).
//!
//! - The world says which routine shows and how long it has played
//!   ([`FishPose`]); each routine step (`fh0?` .. `fhd?`, parts 0 and 1)
//!   plays through the body's action clip slot, so it blends in and back to
//!   the stance over its own op 0x05 words like any action clip. A forever
//!   loop holds while its state lasts; a routine that ends returns the body
//!   to its stance.
//! - The rod is the equipped rod's own model (the body's fishing table plus
//!   the rod's model), posed by the same routine's rod clips at the same
//!   time and drawn in the body's actor space with its actor scale; it shows
//!   only while a routine plays (stowed otherwise).
//! - The line: a thin strand from the rod's tip to a float at the water in
//!   front of the angler while the line is out (ENGINE: re916 found no
//!   float or line model in the owned fishing files; the body file's `po`
//!   model is the hook's sweat drop, so the float stays the engine's).
//! - re916: the sounds the rod's routine plays (its own `SeSep` cues,
//!   `fishing_motions::Rod::cues_between`) fire as the routine passes them
//!   ([`Playback::drain_fishing_sounds`]; the waves are
//!   `FFXI_FISHING_SOUNDS`'s).
use super::*;
use asset_cache::fishing_motions::{self, FishingMotions, Rod, Show};
use glam::Vec3;

/// The routine the world shows on the body.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FishPose {
    pub show: Show,
    /// One play of the routine (the world tick it started).
    pub started: u64,
    /// Ticks since it started.
    pub ticks: f32,
    /// The equipped rod's model (`world_core::fishing::rod_model`).
    pub rod: Option<u16>,
    /// Metres from the feet down to the water (the float's height).
    pub drop: f32,
    /// re922: metres before the feet the float lands (`None`: the engine's
    /// default, a little past the rod's tip).
    pub reach: Option<f32>,
}

#[derive(Clone, Default)]
pub(super) struct FishingBody {
    motions: Option<std::sync::Arc<FishingMotions>>,
    pose: Option<FishPose>,
    /// The routine step on the action clip slot and its serial.
    playing: Option<((Show, u64, usize), u64)>,
    /// The frozen authored body (the default Hume male) set aside while it
    /// fishes on its original-clip presentation.
    legacy: Option<std::sync::Arc<AnimatedCharacter>>,
    /// re916: the routine play the sounds were last fired for (show, start)
    /// and its ticks then.
    heard: Option<((Show, u64), f32)>,
    /// re916: the waves fired since the last drain.
    fired: Vec<u32>,
}

/// Loops a held (forever) step is given on the clip slot; the world
/// re-times it every frame, so it never runs out.
const HOLD_LOOPS: u8 = 255;

/// The rod's bone frames, the routine shown and the rod.
type RodFrames<'a> = (Vec<glam::Mat4>, FishPose, &'a Rod);

impl Playback {
    /// The fishing motion cache (`FFXI_FISHING_MOTIONS`).
    pub fn install_fishing_motions(&mut self, motions: Option<&std::sync::Arc<FishingMotions>>) {
        let same = match (&self.fishing.motions, motions) {
            (Some(a), Some(b)) => std::sync::Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        if !same {
            self.fishing.motions = motions.cloned();
        }
    }
    /// A body switch the fishing presentation asks for: `Some(true)` to
    /// draw the original-clip presentation of a frozen authored body (the
    /// default Hume male, whose authored clips cannot take the owned
    /// routines) while it fishes, `Some(false)` to return to it after. The
    /// caller rebuilds the renderers ([`Self::switch_fishing_body`]).
    pub fn fishing_body_switch(&self) -> Option<bool> {
        // The ground sit, the rider's clips and the crafting kneel need
        // the same body (`shows`).
        let fishing = (self.fishing.pose.is_some() && self.fishing.motions.is_some())
            || self.shows_want_presentation();
        match (fishing, &self.fishing.legacy) {
            (true, None)
                if !self.character.is_original()
                    && self
                        .presentation(self.appearance)
                        .is_some_and(|p| p.is_original()) =>
            {
                Some(true)
            }
            (false, Some(_)) => Some(false),
            _ => None,
        }
    }
    /// Make the switch [`Self::fishing_body_switch`] asks for; the body
    /// starts again from its stance (layers, clips and the pose rebuilt).
    pub fn switch_fishing_body(&mut self, presented: bool) -> Result<(), String> {
        if presented {
            let body = self
                .presentation(self.appearance)
                .ok_or("no original-clip presentation to fish on")?;
            self.fishing.legacy = Some(std::mem::replace(&mut self.character, body));
        } else {
            self.character = self
                .fishing
                .legacy
                .take()
                .ok_or("no authored body to return to")?;
        }
        self.state = Locomotion::Idle;
        self.frame = 0.;
        self.pose = None;
        self.transition = None;
        self.layers = None;
        self.newest_pose = None;
        self.act = None;
        self.motion = None;
        self.motion_clips.clear();
        self.weapon_visibility = None;
        self.dressed = None;
        self.fishing.playing = None;
        self.shows.forget_playing();
        // The weapons are posed by the body they were armed for; the
        // equipment update arms the new body again when it can.
        self.armed = None;
        Ok(())
    }
    fn race_fishing(&self) -> Option<&fishing_motions::RaceFishing> {
        let motions = self.fishing.motions.as_ref()?;
        motions
            .race(self.look_race())
            .filter(|r| self.character.is_original() && r.body.fits(self.bone_count()))
    }
    /// The routine shown (`None`: not fishing). A body without the clips
    /// keeps its stance; the rod still needs the cache.
    pub fn set_fishing(&mut self, pose: Option<FishPose>) {
        self.fishing.pose = pose.filter(|p| p.ticks.is_finite() && p.ticks >= 0.);
        self.fire_fishing_sounds();
        let Some(pose) = self.fishing.pose else {
            if let Some((_, serial)) = self.fishing.playing.take() {
                if self.motion.is_some_and(|m| m.serial == serial) {
                    self.motion = None;
                }
            }
            return;
        };
        let Some(race) = self.race_fishing() else {
            if pose.ticks < 1. {
                log::warn!(
                    "fishing: no routines for this body (cache {}, original {}, race {:?}, bones {})",
                    self.fishing.motions.is_some(),
                    self.character.is_original(),
                    self.look_race(),
                    self.bone_count()
                );
            }
            return;
        };
        let routine = race.body.routine(pose.show);
        if pose.show.ends() && fishing_motions::finished(routine, pose.ticks) {
            // Played: the clip slot finishes on its own and returns.
            return;
        }
        let Some((index, step, local)) = fishing_motions::step_at(routine, pose.ticks) else {
            return;
        };
        let Some([legs, upper]) = race.body.parts(step.family()) else {
            return;
        };
        let (legs, upper) = (legs.clone(), upper.clone());
        let key = (pose.show, pose.started, index);
        let (step, local) = slot_step(
            step,
            local,
            pose.show.ends() && index + 1 == routine.steps().len(),
        );
        match self.fishing.playing {
            Some((k, serial)) if k == key && self.motion.is_some_and(|m| m.serial == serial) => {
                if let Some(m) = &mut self.motion {
                    m.ticks = local;
                }
            }
            _ => {
                self.motion_serial = self.motion_serial.wrapping_add(1);
                let serial = self.motion_serial;
                let live: Vec<u64> = self
                    .layers
                    .iter()
                    .flat_map(|l| l.active())
                    .filter_map(|(layer, _)| layer.motion.map(|m| m.serial))
                    .chain(self.motion.map(|m| m.serial))
                    .collect();
                self.motion_clips.retain(|(s, _)| live.contains(s));
                self.motion_clips.push((serial, [legs, upper]));
                self.motion = Some(MotionClock {
                    serial,
                    places: false,
                    step,
                    ticks: local,
                });
                self.strike = None;
                self.fishing.playing = Some((key, serial));
            }
        }
    }
    /// re916: the rod routine's cues the pose passed since the last frame.
    fn fire_fishing_sounds(&mut self) {
        let Some((rod, pose)) = self.shown_rod() else {
            self.fishing.heard = None;
            return;
        };
        let key = (pose.show, pose.started);
        let from = match self.fishing.heard {
            Some((k, t)) if k == key && t <= pose.ticks => t,
            _ => 0.,
        };
        let waves = rod.cues_between(pose.show, from, pose.ticks);
        self.fishing.fired.extend(waves);
        self.fishing.heard = Some((key, pose.ticks));
    }
    /// re916: the fishing waves fired since the last call (wave ids,
    /// `asset_cache::fishing_sounds`).
    pub fn drain_fishing_sounds(&mut self) -> Vec<u32> {
        std::mem::take(&mut self.fishing.fired)
    }
    /// The equipped rod's model while a routine shows (and the body has
    /// the cache): the rod is drawn; otherwise it is stowed.
    fn shown_rod(&self) -> Option<(&Rod, FishPose)> {
        let pose = self.fishing.pose?;
        let race = self.race_fishing()?;
        let routine = race.body.routine(pose.show);
        if pose.show.ends() && fishing_motions::finished(routine, pose.ticks) {
            return None;
        }
        Some((race.rod(pose.rod?)?, pose))
    }
    /// The rod's identity while drawn (race, model): its surface changes
    /// only with it.
    pub fn fishing_rod_key(&self) -> Option<(u8, u16)> {
        self.shown_rod()
            .map(|(rod, _)| (self.look_race() as u8, rod.model))
    }
    fn rod_frames(&self) -> Option<Result<RodFrames<'_>, String>> {
        let (rod, pose) = self.shown_rod()?;
        let scale = self.character.original_scale()?;
        Some(
            rod.pose(pose.show, pose.ticks, scale)
                .map(|f| (f, pose, rod)),
        )
    }
    /// The rod's mesh in the body's actor space (`None`: stowed).
    pub fn fishing_rod_mesh(&self) -> Option<Result<MeshData, String>> {
        Some(
            self.rod_frames()?
                .and_then(|(frames, _, rod)| rod.mesh(&frames)),
        )
    }
    pub fn fishing_rod_surface(&self) -> Option<Result<engine::surface::MeshSurface, String>> {
        let (rod, _) = self.shown_rod()?;
        Some(rod.surface())
    }
    /// The line while it is out, actor space (`None`: no line).
    pub fn fishing_line_mesh(&self) -> Option<Result<MeshData, String>> {
        let (frames, pose, _) = match self.rod_frames()? {
            Ok(v) => v,
            Err(e) => return Some(Err(e)),
        };
        let routine = self.race_fishing()?.body.routine(pose.show);
        // The line goes out with the cast's throw (its second step).
        if !pose.show.line()
            || (pose.show == Show::Cast
                && fishing_motions::step_at(routine, pose.ticks).is_none_or(|(i, ..)| i == 0))
        {
            return None;
        }
        let tip = Rod::tip(&frames)?;
        let scale = self.character.original_scale().unwrap_or(1.);
        Some(Ok(line_mesh(
            tip,
            float_point(tip, pose.show, pose.drop, pose.reach, scale),
            if matches!(pose.show, Show::Cast) {
                0.12
            } else {
                0.02
            },
        )))
    }
}

/// A routine step as the clip slot plays it, and the ticks into it. The
/// routine's last step of an ending routine keeps its loops (the slot ends
/// it and the body returns over its blend-out); every other step is held
/// by the world until the next one starts: a forever loop wraps within its
/// cycle, a finite one stops at its last frame.
pub(super) fn slot_step(
    step: asset_cache::original_states::Step,
    ticks: f32,
    last: bool,
) -> (asset_cache::original_states::Step, f32) {
    if last {
        return (step, ticks);
    }
    let d = f32::from(step.duration().max(1));
    let ticks = if step.loops() == 0 {
        ticks % d
    } else {
        ticks.min(d * f32::from(step.loops()) - 0.01)
    };
    (fishing_motions::with_loops(step, HOLD_LOOPS), ticks.max(0.))
}

/// The float's place (source space: X forward, Y down, Z left): `reach`
/// metres before the feet (re922: the spot the cast found; without one,
/// ahead of the tip), on the water `drop` metres below the feet, swung
/// toward the side the fish pulls.
pub fn float_point(tip: Vec3, show: Show, drop: f32, reach: Option<f32>, scale: f32) -> Vec3 {
    let side = match show {
        Show::PullLeft => 1.2,
        Show::PullRight => -1.2,
        _ => 0.,
    };
    Vec3::new(
        reach.map_or(tip.x.max(0.) + 2.5 * scale, |r| r.clamp(0., 12.)),
        drop.clamp(-1., 12.),
        tip.z + side * scale,
    )
}

/// A thin strand from `a` to `b` (source space) sagging by `sag` of its
/// length, as two crossed ribbons, in the engine's actor space.
pub fn line_mesh(a: Vec3, b: Vec3, sag: f32) -> MeshData {
    const SEGMENTS: usize = 12;
    const HALF_WIDTH: f32 = 0.006;
    let colour = [0.86, 0.86, 0.82];
    let engine = fishing_motions::to_engine;
    let length = a.distance(b);
    let points: Vec<Vec3> = (0..=SEGMENTS)
        .map(|i| {
            let t = i as f32 / SEGMENTS as f32;
            // Y down: the sag is +Y.
            let dip = 4. * t * (1. - t) * sag * length;
            engine(a.lerp(b, t) + Vec3::Y * dip)
        })
        .collect();
    let mut mesh = MeshData::new();
    for pair in points.windows(2) {
        let (p, q) = (pair[0], pair[1]);
        let along = (q - p).normalize_or_zero();
        let up = if along.y.abs() > 0.95 {
            Vec3::X
        } else {
            Vec3::Y
        };
        let side = along.cross(up).normalize_or_zero() * HALF_WIDTH;
        let lift = along.cross(side).normalize_or_zero() * HALF_WIDTH;
        for offset in [side, lift] {
            let n = along.cross(offset).normalize_or_zero().to_array();
            let [p0, p1, q0, q1] =
                [p - offset, p + offset, q - offset, q + offset].map(|v| v.to_array());
            mesh.push_triangle(p0, q0, p1, n, colour);
            mesh.push_triangle(p1, q0, q1, n, colour);
            // Both faces (the renderer may cull).
            mesh.push_triangle(p0, p1, q0, n, colour);
            mesh.push_triangle(p1, q1, q0, n, colour);
        }
    }
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slot_steps_hold_until_the_next_step_and_the_last_one_ends() {
        let step = fishing_motions::step;
        let cast = step(*b"fh0", 0, 136, 1);
        let (step_, t) = slot_step(cast, 500., false);
        assert_eq!(step_.loops(), HOLD_LOOPS);
        assert!(t < 136. && t > 135.9, "held at its last frame");
        let hold = step(*b"fh2", 10, 76, 0);
        let (step_, t) = slot_step(hold, 76. * 3. + 10., false);
        assert_eq!((step_.loops(), t), (HOLD_LOOPS, 10.));
        let last = step(*b"fh4", 168, 124, 1);
        let (step, t) = slot_step(last, 50., true);
        assert_eq!((step.loops(), t), (1, 50.));
    }

    /// Opt-in offscreen proof (`FFXI_FISHING_PROOF_DIR`, a NEW absolute
    /// directory, with `FFXI_ARMORY_TEST_REGISTRY` and `FFXI_DATA_DIR`):
    /// every original body of the registry casting, waiting with the line
    /// out, at the bite, pulled left and right and landing the catch, with
    /// the Carbon Fishing Rod and its line, one PNG each.
    #[test]
    fn fishing_offscreen_proof() {
        let (Some(dir), Some(path), Some(root)) = (
            std::env::var_os("FFXI_FISHING_PROOF_DIR"),
            std::env::var_os("FFXI_ARMORY_TEST_REGISTRY"),
            owned_tests::reference(),
        ) else {
            return;
        };
        let dir = std::path::PathBuf::from(dir);
        assert!(dir.is_absolute(), "absolute proof directory");
        std::fs::create_dir(&dir).unwrap();
        let registry = asset_cache::avatar::Registry::read(std::path::Path::new(&path)).unwrap();
        let (_, motions) = fishing_motions::bake(std::path::Path::new(&root)).unwrap();
        let motions = std::sync::Arc::new(motions);
        let gpu = renderer::Headless::new().expect("fishing proof requires a GPU");
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let render = |p: &Playback, file: &str| {
            let body = p.mesh().unwrap();
            let mut scene = renderer::mesh::MeshRenderer::new(&gpu.device, format);
            let mut actor = renderer::mesh::MeshRenderer::new(&gpu.device, format);
            actor.upload_dynamic(&gpu.device, &gpu.queue, &body);
            actor
                .attach_surface(&gpu.device, &gpu.queue, &body, &p.surface().unwrap())
                .unwrap();
            let mut rod = renderer::mesh::MeshRenderer::new(&gpu.device, format);
            let rod_mesh = p.fishing_rod_mesh().unwrap().unwrap();
            rod.upload_dynamic(&gpu.device, &gpu.queue, &rod_mesh);
            rod.attach_surface(
                &gpu.device,
                &gpu.queue,
                &rod_mesh,
                &p.fishing_rod_surface().unwrap().unwrap(),
            )
            .unwrap();
            let mut line = renderer::mesh::MeshRenderer::new(&gpu.device, format);
            let line_mesh = p.fishing_line_mesh().map(|m| m.unwrap());
            if let Some(m) = &line_mesh {
                line.upload(&gpu.device, &gpu.queue, m);
            }
            let bounds = body.bounds().unwrap();
            let center = Vec3::from(bounds.center()) + Vec3::Z * 0.8;
            let radius = 2.2 * Vec3::from(bounds.size()).length().max(1.);
            let fov = std::f32::consts::FRAC_PI_4;
            let eye = center + Vec3::new(1., 0.35, 0.25).normalize() * (radius / (fov * 0.5).sin());
            let vp = renderer::perspective(fov, 1., radius * 0.01, radius * 8.)
                * glam::Mat4::look_at_rh(eye, center, Vec3::Y);
            let mut refs = vec![&mut actor, &mut rod];
            if line_mesh.is_some() {
                refs.push(&mut line);
            }
            let frame = scene.render_offscreen_with_actors(
                &gpu.device,
                &gpu.queue,
                (vp, eye),
                (480, 480),
                &mut refs,
                None,
            );
            std::fs::write(dir.join(file), frame.png_bytes()).unwrap();
        };
        let mut drawn = 0;
        for appearance in Appearance::ALL {
            let Some(character) = registry
                .presentation(appearance.body())
                .or_else(|| registry.character(appearance).ok())
            else {
                continue;
            };
            if !character.is_original() {
                continue;
            }
            let mut p = Playback::from_shared(character.clone());
            p.appearance = appearance;
            p.install_fishing_motions(Some(&motions));
            for _ in 0..10 {
                p.update(false, true, 1. / 60.).unwrap();
            }
            let key = format!("{:?}", p.look_race()).to_lowercase();
            for (show, until, label) in [
                (Show::Cast, 70., "1-cast"),
                (Show::Cast, 400., "2-line-out"),
                (Show::Bite, 40., "3-bite"),
                (Show::PullLeft, 40., "4-pull-left"),
                (Show::PullRight, 40., "5-pull-right"),
                (Show::Caught, 150., "6-caught"),
            ] {
                let mut t = 0.;
                while t < until {
                    p.set_fishing(Some(FishPose {
                        show,
                        started: label.len() as u64,
                        ticks: t,
                        rod: Some(4),
                        drop: 1.5,
                        reach: None,
                    }));
                    p.update(false, true, 1. / 60.).unwrap();
                    t += 1.;
                }
                render(&p, &format!("{key}-{label}.png"));
                drawn += 1;
            }
            p.set_fishing(None);
        }
        assert!(drawn >= 24, "{drawn} frames");
    }

    /// The default Hume male (the frozen authored body) fishes on its
    /// original-clip presentation and returns to its own body after
    /// (`FFXI_ARMORY_TEST_REGISTRY` and `FFXI_DATA_DIR`).
    #[test]
    fn the_authored_hume_male_fishes_on_its_presentation_and_returns() {
        let (Some(path), Some(root)) = (
            std::env::var_os("FFXI_ARMORY_TEST_REGISTRY"),
            owned_tests::reference(),
        ) else {
            return;
        };
        let root = std::path::Path::new(&root);
        let registry = std::sync::Arc::new(
            asset_cache::avatar::Registry::read(std::path::Path::new(&path)).unwrap(),
        );
        let canonical = AnimatedCharacter::load_hume_appearances(root).unwrap();
        let mut p = Playback::with_registry(canonical, registry).unwrap();
        assert!(!p.character.is_original(), "the authored Hume male");
        let (_, motions) = fishing_motions::bake(root).unwrap();
        p.install_fishing_motions(Some(&std::sync::Arc::new(motions)));
        assert_eq!(p.fishing_body_switch(), None);
        let pose = |ticks| FishPose {
            show: Show::Cast,
            started: 3,
            ticks,
            rod: Some(4),
            drop: 2.,
            reach: None,
        };
        p.set_fishing(Some(pose(0.)));
        assert_eq!(p.fishing_body_switch(), Some(true));
        p.switch_fishing_body(true).unwrap();
        assert!(p.character.is_original());
        assert_eq!(p.fishing_body_switch(), None);
        for t in 0..200 {
            p.set_fishing(Some(pose(t as f32)));
            p.update(false, true, 1. / 60.).unwrap();
        }
        assert_eq!(p.action_motion().map(|m| m.0), Some(*b"fh1"));
        assert!(p.fishing_rod_mesh().unwrap().is_ok());
        p.mesh().unwrap();
        p.set_fishing(None);
        assert_eq!(p.fishing_body_switch(), Some(false));
        p.switch_fishing_body(false).unwrap();
        assert!(!p.character.is_original() && p.fishing_body_switch().is_none());
        p.update(false, true, 1. / 60.).unwrap();
        p.mesh().unwrap();
    }

    /// The owned routines and the rod on every original body of a registry
    /// (`FFXI_ARMORY_TEST_REGISTRY` and `FFXI_DATA_DIR`): the rod is drawn
    /// while a routine shows and stowed before and after; the body takes
    /// each step's clip and returns once the result has played.
    #[test]
    fn owned_routines_and_rod_on_every_registry_body() {
        let (Some(path), Some(root)) = (
            std::env::var_os("FFXI_ARMORY_TEST_REGISTRY"),
            owned_tests::reference(),
        ) else {
            return;
        };
        let registry = asset_cache::avatar::Registry::read(std::path::Path::new(&path)).unwrap();
        let (_, motions) = fishing_motions::bake(std::path::Path::new(&root)).unwrap();
        let motions = std::sync::Arc::new(motions);
        let tick = 1. / 60.;
        let mut checked = 0;
        for appearance in Appearance::ALL {
            let Some(character) = registry
                .presentation(appearance.body())
                .or_else(|| registry.character(appearance).ok())
            else {
                continue;
            };
            if !character.is_original() || character.states().is_none() {
                continue;
            }
            let mut p = Playback::from_shared(character.clone());
            p.appearance = appearance;
            for _ in 0..20 {
                p.update(false, true, tick).unwrap();
            }
            let idle = p.pose.clone().unwrap().checkpoint_joints();
            let pose = |show, ticks| FishPose {
                show,
                started: 7,
                ticks,
                rod: Some(4),
                drop: 2.,
                reach: None,
            };
            // Without the cache nothing plays and no rod is drawn.
            p.set_fishing(Some(pose(Show::Cast, 0.)));
            assert!(p.fishing_rod_mesh().is_none() && p.action_motion().is_none());
            p.install_fishing_motions(Some(&motions));
            p.set_fishing(None);
            assert!(p.fishing_rod_mesh().is_none(), "{appearance:?}: stowed");
            let mut ticks = 0.;
            let run = |p: &mut Playback, show, until: f32, ticks: &mut f32| {
                while *ticks < until {
                    p.set_fishing(Some(pose(show, *ticks)));
                    p.update(false, true, tick).unwrap();
                    *ticks += 1.;
                }
            };
            run(&mut p, Show::Cast, 60., &mut ticks);
            assert_eq!(
                p.action_motion().map(|m| m.0),
                Some(*b"fh0"),
                "{appearance:?}"
            );
            let rod = p.fishing_rod_mesh().unwrap().unwrap();
            assert_eq!(
                rod.vertices.len(),
                p.fishing_rod_surface().unwrap().unwrap().vertices.len()
            );
            assert_eq!(p.fishing_rod_key(), Some((p.look_race() as u8, 4)));
            assert!(p.fishing_line_mesh().is_none(), "the line is not yet out");
            run(&mut p, Show::Cast, 400., &mut ticks);
            assert_eq!(p.action_motion().map(|m| m.0), Some(*b"fh1"));
            assert!(p.fishing_line_mesh().unwrap().is_ok(), "the line is out");
            let posed = p.pose.clone().unwrap().checkpoint_joints();
            assert_ne!(posed, idle, "{appearance:?}: the body fishes");
            // The rod moves with the routine.
            let later = p.fishing_rod_mesh().unwrap().unwrap();
            assert_ne!(later.vertices, rod.vertices);
            // The fight: the pulls swing it; the result plays and ends.
            ticks = 0.;
            run(&mut p, Show::PullLeft, 40., &mut ticks);
            assert_eq!(p.action_motion().map(|m| m.0), Some(*b"fhd"));
            ticks = 0.;
            run(&mut p, Show::Caught, 200., &mut ticks);
            assert_eq!(p.action_motion().map(|m| m.0), Some(*b"fh4"));
            assert!(p.fishing_rod_mesh().is_some() && p.fishing_line_mesh().is_none());
            run(&mut p, Show::Caught, 420., &mut ticks);
            assert!(p.action_motion().is_none(), "{appearance:?}: played");
            assert!(
                p.fishing_rod_mesh().is_none(),
                "{appearance:?}: stowed after"
            );
            // Ending the show at once clears the clip and the rod.
            ticks = 0.;
            run(&mut p, Show::Bite, 30., &mut ticks);
            assert!(p.action_motion().is_some() && p.fishing_rod_mesh().is_some());
            p.set_fishing(None);
            p.update(false, true, tick).unwrap();
            assert!(p.action_motion().is_none() && p.fishing_rod_mesh().is_none());
            checked += 1;
        }
        assert!(checked >= 4, "{checked} original bodies");
    }

    #[test]
    fn the_line_runs_from_the_tip_to_the_float_and_sags() {
        let tip = Vec3::new(2.4, -2.0, 0.);
        let float = float_point(tip, Show::Cast, 1.5, None, 1.);
        assert_eq!(float, Vec3::new(4.9, 1.5, 0.));
        let mesh = line_mesh(tip, float, 0.12);
        assert_eq!(mesh.vertices.len(), 12 * 2 * 4 * 3);
        let engine = fishing_motions::to_engine;
        let ends = [engine(tip), engine(float)];
        for end in ends {
            assert!(mesh
                .vertices
                .iter()
                .any(|v| Vec3::from(v.position).distance(end) < 0.01));
        }
        // The middle hangs below the straight line (engine Y up).
        let mid = engine(tip.lerp(float, 0.5));
        let below = mesh
            .vertices
            .iter()
            .map(|v| Vec3::from(v.position))
            .min_by(|a, b| {
                let flat = |p: &Vec3| glam::Vec2::new(p.x - mid.x, p.z - mid.z).length();
                flat(a).total_cmp(&flat(b))
            })
            .unwrap();
        assert!(below.y < mid.y - 0.3, "{below:?} {mid:?}");
        // The pulls swing the float to the angler's side (source +Z left).
        assert!(float_point(tip, Show::PullLeft, 1.5, None, 1.).z > 1.);
        assert!(float_point(tip, Show::PullRight, 1.5, None, 1.).z < -1.);
    }
}
