//! The ground sit and the rider's clips on an original-clip body
//! ([`asset_cache::body_shows`], `FFXI_BODY_SHOWS`).
//!
//! - **Sit.** The world says which routine shows and how long it has
//!   played ([`ShowPose`]); each routine step plays through the body's
//!   action clip slot, as the fishing routines do, so it blends in and
//!   back to the stance over its own op 0x05 words. The seated loop holds
//!   while the sit lasts.
//! - **Ride.** While the world has a ride the body plays its own riding
//!   clip (still, walk, run or the back step, [`ride_clip`]) as a held
//!   loop on the same slot. The clips lift the hips to the saddle
//!   themselves, so the body is drawn at the mount's place. Getting off
//!   plays the `coff` routine.
//!
//! - **Synthesis.** The kneel with the crafting clip, then the stand
//!   (`crate::synth_show`), as two more routines.
//!
//! - **Using an item.** Taking it out and releasing it
//!   (`crate::item_show`), as one more.
//!
//! A body without the cache, or one whose skeleton the clips do not fit,
//! keeps its stance.
use super::*;
use asset_cache::body_shows::{BodyShows, RaceShows, Ride, Show};

/// A routine the world shows on the body.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShowPose {
    pub show: Show,
    /// Ticks since the routine started.
    pub ticks: f32,
}

/// What the slot is playing for this module.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Playing {
    Step(Show, usize),
    Ride(Ride),
}

#[derive(Clone, Default)]
pub(super) struct ShowBody {
    shows: Option<std::sync::Arc<BodyShows>>,
    /// What plays on the action clip slot, its serial and (for a riding
    /// loop) the ticks into it.
    playing: Option<(Playing, u64, f32)>,
    /// A routine or a riding clip is asked for this frame.
    wanted: bool,
    /// Ticks the riding clip now playing has played.
    ride_age: f32,
}

impl ShowBody {
    /// The body was rebuilt: nothing of this module plays on it.
    pub(super) fn forget_playing(&mut self) {
        self.playing = None;
        self.ride_age = 0.;
    }
}

/// Loops a held step is given on the clip slot; it is re-timed every
/// frame, so it never runs out.
const HOLD_LOOPS: u8 = 255;

impl Playback {
    /// The body shows cache (`FFXI_BODY_SHOWS`).
    pub fn install_body_shows(&mut self, shows: Option<&std::sync::Arc<BodyShows>>) {
        let same = match (&self.shows.shows, shows) {
            (Some(a), Some(b)) => std::sync::Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        if !same {
            self.shows.shows = shows.cloned();
        }
    }
    fn race_shows(&self) -> Option<&RaceShows> {
        self.shows
            .shows
            .as_ref()?
            .race(self.look_race())
            .filter(|r| self.character.is_original() && r.fits(self.bone_count()))
    }
    /// Whether this body can show the cache's routines: on its own
    /// original clips, or (the default Hume male, whose authored clips
    /// cannot take them) on its original-clip presentation, which
    /// [`Self::fishing_body_switch`] asks for while one is wanted.
    fn show_capable(&self) -> Option<&RaceShows> {
        let race = self.shows.shows.as_ref()?.race(self.look_race())?;
        if self.character.is_original() {
            race.fits(self.bone_count()).then_some(race)
        } else {
            self.presentation(self.appearance)
                .is_some_and(|p| p.is_original())
                .then_some(race)
        }
    }
    /// Whether the body must be on its original-clip presentation for a
    /// routine wanted now.
    pub(super) fn shows_want_presentation(&self) -> bool {
        self.shows.wanted && self.shows.shows.is_some()
    }
    /// Whether this body can show the rider's clips.
    pub fn can_ride(&self) -> bool {
        self.show_capable().is_some()
    }
    /// The crafting kneel's length before the crafting clip and the
    /// stand's length, when this body can show them.
    pub fn craft_times(&self) -> Option<(u16, u16)> {
        let race = self.show_capable()?;
        Some((
            race.routine(Show::Craft).steps().get(1)?.start(),
            race.routine(Show::Rise).length(),
        ))
    }
    /// The ticks into the item use at which the item is released, and its
    /// length, when this body can show it.
    pub fn item_times(&self) -> Option<(u16, u16)> {
        let race = self.show_capable()?;
        Some((race.item_release()?, race.routine(Show::UseItem).length()))
    }
    /// The hips' height above the body's origin in the riding clip now
    /// playing, once the clip has blended in, and whether that clip is
    /// the still one (which does not bob). The mount is sized by it
    /// (`crate::chocobo_ride::fit`).
    pub fn ride_seat(&self) -> Option<(bool, f32)> {
        /// Past the clip's blend-in.
        const SETTLED: f32 = 30.;
        /// The hips of a PC skeleton.
        const HIPS: usize = 2;
        let (Playing::Ride(ride), serial, _) = self.shows.playing? else {
            return None;
        };
        if self.shows.ride_age < SETTLED || self.motion.is_none_or(|m| m.serial != serial) {
            return None;
        }
        let (_, bones, _) = self.action_effect_pose().ok()?;
        // Source space: Y down.
        let hips = -bones.get(HIPS)?.w_axis.y;
        (hips.is_finite() && hips > 0.).then_some((ride == Ride::Still, hips))
    }
    /// How far through its riding clip the body is (0..1), for the mount
    /// to keep step.
    pub fn ride_phase(&self) -> Option<f32> {
        let (Playing::Ride(_), serial, at) = self.shows.playing? else {
            return None;
        };
        let m = self.motion.filter(|m| m.serial == serial)?;
        let cycle = f32::from(m.step.duration());
        (cycle > 0.).then(|| (at / cycle).rem_euclid(1.))
    }
    fn end_show(&mut self) {
        if let Some((_, serial, _)) = self.shows.playing.take() {
            if self.motion.is_some_and(|m| m.serial == serial) {
                self.motion = None;
            }
        }
    }
    fn start_show(
        &mut self,
        playing: Playing,
        step: asset_cache::original_states::Step,
        ticks: f32,
        clips: [formats::motion::Motion; 2],
    ) {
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
        self.motion_clips.push((serial, clips));
        self.motion = Some(MotionClock {
            serial,
            places: false,
            step,
            ticks,
        });
        self.strike = None;
        self.shows.playing = Some((playing, serial, ticks));
    }
    /// The routine shown (`None`: none). Call once a frame, before the
    /// body's action update.
    pub fn set_body_show(&mut self, pose: Option<ShowPose>) {
        let pose = pose.filter(|p| p.ticks.is_finite() && p.ticks >= 0.);
        self.shows.wanted = pose.is_some();
        let Some(pose) = pose else {
            if matches!(self.shows.playing, Some((Playing::Step(..), ..))) {
                self.end_show();
            }
            return;
        };
        let Some(race) = self.race_shows() else {
            return;
        };
        if !race.has(pose.show) {
            return;
        }
        let routine = race.routine(pose.show);
        if pose.show.ends() && asset_cache::fishing_motions::finished(routine, pose.ticks) {
            // Played: the clip slot finishes on its own and returns.
            return;
        }
        let Some((index, step, local)) = asset_cache::fishing_motions::step_at(routine, pose.ticks)
        else {
            return;
        };
        let Some([legs, upper]) = race.parts(pose.show, step.family()) else {
            return;
        };
        let clips = [legs.clone(), upper.clone()];
        let (step, local) = super::fishing::slot_step(
            step,
            local,
            pose.show.ends() && index + 1 == routine.steps().len(),
        );
        let key = Playing::Step(pose.show, index);
        match self.shows.playing {
            Some((k, serial, _)) if k == key && self.motion.is_some_and(|m| m.serial == serial) => {
                if let Some(m) = &mut self.motion {
                    m.ticks = local;
                }
            }
            _ => self.start_show(key, step, local, clips),
        }
    }
    /// The rider's clip (`None`: not riding). Call once a frame with the
    /// frame's ticks, before the body's action update.
    pub fn set_ride(&mut self, ride: Option<Ride>, ticks: f32) {
        self.shows.wanted = ride.is_some();
        let Some(ride) = ride else {
            if matches!(self.shows.playing, Some((Playing::Ride(_), ..))) {
                self.end_show();
            }
            return;
        };
        let Some(race) = self.race_shows() else {
            return;
        };
        // A cache baked before the back step plays the walk for it.
        let Some((ride, [legs, upper])) = race.ride_played(ride) else {
            return;
        };
        // One cycle of the clip at its own rate, as a held loop.
        let cycle = asset_cache::original_blend::cycle_ticks(legs);
        if !cycle.is_finite() || cycle < 1. {
            return;
        }
        let duration = cycle.round().clamp(1., f32::from(u16::MAX)) as u16;
        let step = asset_cache::fishing_motions::with_loops(
            asset_cache::fishing_motions::step(ride.family(), 0, duration, 0),
            HOLD_LOOPS,
        );
        let key = Playing::Ride(ride);
        let advance = if ticks.is_finite() && ticks > 0. {
            ticks.min(20.)
        } else {
            0.
        };
        match self.shows.playing {
            Some((k, serial, at))
                if k == key && self.motion.is_some_and(|m| m.serial == serial) =>
            {
                self.shows.ride_age += advance;
                let at = (at + advance) % f32::from(duration);
                if let Some(m) = &mut self.motion {
                    m.ticks = at;
                }
                self.shows.playing = Some((k, serial, at));
            }
            _ => {
                let clips = [legs.clone(), upper.clone()];
                self.start_show(key, step, 0., clips);
                self.shows.ride_age = 0.;
            }
        }
    }
}

/// The rider's clip, chosen as the clip on foot is
/// ([`super::gait_at`], `super::back_gait`): still when the body does not
/// move, the back step while it steps back, the walk while its measured
/// rate `rate` is in the walk band of a body whose walk and run are
/// `scale` times the original's (the mount's speed over the run's, times
/// the Gameplay movement rate), else the run. A rate not measured yet
/// runs.
pub fn ride_clip(moving: bool, back: bool, rate: Option<f32>, scale: f32) -> Ride {
    if !moving {
        Ride::Still
    } else if back {
        Ride::Back
    } else {
        match rate.and_then(|r| super::gait_at(r, scale)) {
            Some((Locomotion::Walk, _)) => Ride::Walk,
            _ => Ride::Run,
        }
    }
}

/// The routine the world's emote shows on the body, when it is one of the
/// ground sit's: sitting down and the seated loop are one play of `sit0`
/// (its first step, then its loop), standing up is `sit2`.
pub fn sit_pose(emote: Option<world_core::emote::Active>) -> Option<ShowPose> {
    use world_core::emote::Kind;
    let e = emote?;
    let (show, ticks) = match e.kind {
        Kind::SitDown => (Show::SitDown, f32::from(e.elapsed)),
        Kind::SitHold => (
            Show::SitDown,
            f32::from(Kind::SitDown.ticks()) + f32::from(e.elapsed),
        ),
        Kind::SitUp => (Show::SitUp, f32::from(e.elapsed)),
        _ => return None,
    };
    Some(ShowPose { show, ticks })
}

#[cfg(test)]
mod tests {
    use super::*;
    use world_core::emote::{Active, Kind};

    #[test]
    fn the_rider_walks_runs_and_steps_back_as_on_foot() {
        // At the mount's 1.6 times: the walk band ends at 0.8.
        let scale = 1.6;
        assert_eq!(ride_clip(false, false, Some(2.), scale), Ride::Still);
        assert_eq!(ride_clip(false, true, Some(0.3), scale), Ride::Still);
        assert_eq!(ride_clip(true, true, Some(2.), scale), Ride::Back);
        assert_eq!(ride_clip(true, false, Some(0.3), scale), Ride::Walk);
        assert_eq!(ride_clip(true, false, Some(0.8), scale), Ride::Walk);
        assert_eq!(ride_clip(true, false, Some(0.81), scale), Ride::Run);
        assert_eq!(ride_clip(true, false, Some(1.6), scale), Ride::Run);
        // Not measured yet, or a measured stop while moving: the run.
        assert_eq!(ride_clip(true, false, None, scale), Ride::Run);
        assert_eq!(ride_clip(true, false, Some(0.), scale), Ride::Run);
        // A nonsense scale is the original's.
        assert_eq!(ride_clip(true, false, Some(0.6), f32::NAN), Ride::Run);
        assert_eq!(ride_clip(true, false, Some(0.4), 0.), Ride::Walk);
    }

    fn joints(p: &Playback) -> Vec<([f32; 3], [f32; 4], [f32; 3])> {
        p.pose.clone().unwrap().checkpoint_joints()
    }

    /// The owned routines on every original body of a registry
    /// (`FFXI_ARMORY_TEST_REGISTRY` and `FFXI_DATA_DIR`): the body sits,
    /// holds, stands and returns; rides still and running; gets off;
    /// kneels, crafts and rises.
    #[test]
    fn owned_sit_ride_and_craft_on_every_registry_body() {
        let (Some(path), Some(root)) = (
            std::env::var_os("FFXI_ARMORY_TEST_REGISTRY"),
            owned_tests::reference(),
        ) else {
            return;
        };
        let registry = asset_cache::avatar::Registry::read(std::path::Path::new(&path)).unwrap();
        let (shows, left_out) = asset_cache::body_shows::bake(std::path::Path::new(&root)).unwrap();
        assert!(left_out.is_empty(), "{left_out:?}");
        let shows = std::sync::Arc::new(shows);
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
            let idle = joints(&p);
            // Without the cache nothing plays.
            p.set_body_show(Some(ShowPose {
                show: Show::SitDown,
                ticks: 0.,
            }));
            assert!(p.action_motion().is_none() && !p.can_ride());
            p.install_body_shows(Some(&shows));
            assert!(p.can_ride(), "{appearance:?}");
            let run = |p: &mut Playback, show, from: u32, until: u32| {
                for t in from..until {
                    p.set_ride(None, 1.);
                    p.set_body_show(Some(ShowPose {
                        show,
                        ticks: t as f32,
                    }));
                    p.update(false, true, tick).unwrap();
                }
            };
            let rest = |p: &mut Playback, frames: u32| {
                for _ in 0..frames {
                    p.set_ride(None, 1.);
                    p.set_body_show(None);
                    p.update(false, true, tick).unwrap();
                }
            };
            // Sit: down, the seated loop held well past its cycle, up.
            run(&mut p, Show::SitDown, 0, 60);
            assert_eq!(
                p.action_motion().map(|m| m.0),
                Some(*b"si0"),
                "{appearance:?}"
            );
            run(&mut p, Show::SitDown, 60, 700);
            assert_eq!(
                p.action_motion().map(|m| m.0),
                Some(*b"si1"),
                "{appearance:?}"
            );
            let seated = joints(&p);
            assert_ne!(seated, idle, "{appearance:?}: the body sits");
            run(&mut p, Show::SitUp, 0, 60);
            assert_eq!(
                p.action_motion().map(|m| m.0),
                Some(*b"si2"),
                "{appearance:?}"
            );
            run(&mut p, Show::SitUp, 60, 200);
            rest(&mut p, 60);
            assert!(p.action_motion().is_none(), "{appearance:?}: stood up");
            // Ride: still, then running, held; then getting off.
            for _ in 0..300 {
                p.set_ride(Some(Ride::Still), 1.);
                p.update(false, true, tick).unwrap();
            }
            assert_eq!(
                p.action_motion().map(|m| m.0),
                Some(*b"chi"),
                "{appearance:?}"
            );
            let mounted = joints(&p);
            assert_ne!(mounted, idle, "{appearance:?}: the body rides");
            assert_ne!(mounted, seated, "{appearance:?}");
            for _ in 0..300 {
                p.set_ride(Some(Ride::Run), 1.);
                p.update(false, true, tick).unwrap();
            }
            assert_eq!(
                p.action_motion().map(|m| m.0),
                Some(*b"run"),
                "{appearance:?}"
            );
            assert_ne!(joints(&p), mounted, "{appearance:?}: the rider runs");
            run(&mut p, Show::GetOff, 0, 60);
            assert_eq!(
                p.action_motion().map(|m| m.0),
                Some(*b"ch1"),
                "{appearance:?}"
            );
            run(&mut p, Show::GetOff, 60, 260);
            rest(&mut p, 60);
            assert!(p.action_motion().is_none(), "{appearance:?}: got off");
            // Craft: the kneel, the crafting clip held, the stand.
            let (kneel, rise) = p.craft_times().unwrap();
            assert_eq!((kneel, rise), (52, 56));
            run(&mut p, Show::Craft, 0, 40);
            assert_eq!(
                p.action_motion().map(|m| m.0),
                Some(*b"rx0"),
                "{appearance:?}"
            );
            run(&mut p, Show::Craft, 40, 900);
            assert_eq!(
                p.action_motion().map(|m| m.0),
                Some(*b"ri0"),
                "{appearance:?}"
            );
            let crafting = joints(&p);
            assert_ne!(crafting, idle, "{appearance:?}: the body crafts");
            run(&mut p, Show::Rise, 0, 30);
            assert_eq!(
                p.action_motion().map(|m| m.0),
                Some(*b"rx2"),
                "{appearance:?}"
            );
            run(&mut p, Show::Rise, 30, 56);
            rest(&mut p, 90);
            assert!(p.action_motion().is_none(), "{appearance:?}: rose");
            p.mesh().unwrap();
            checked += 1;
        }
        assert!(checked >= 7, "only {checked} registry bodies checked");
    }

    /// Opt-in offscreen proof (`FFXI_BODY_SHOWS_PROOF_DIR`, a NEW absolute
    /// directory, with `FFXI_ARMORY_TEST_REGISTRY` and `FFXI_DATA_DIR`):
    /// every original body of the registry seated, riding still, running,
    /// walking and stepping back, getting off, and crafting, one PNG each.
    /// The rider's own mount (from the install) is drawn under the rider at
    /// the same place playing the clip of the rider's clip's name, as the
    /// game draws it (`crate::chocobo_ride::mount_clip`).
    #[test]
    fn body_shows_offscreen_proof() {
        let (Some(dir), Some(path), Some(root)) = (
            std::env::var_os("FFXI_BODY_SHOWS_PROOF_DIR"),
            std::env::var_os("FFXI_ARMORY_TEST_REGISTRY"),
            owned_tests::reference(),
        ) else {
            return;
        };
        let dir = std::path::PathBuf::from(dir);
        assert!(dir.is_absolute(), "absolute proof directory");
        std::fs::create_dir(&dir).unwrap();
        let registry = asset_cache::avatar::Registry::read(std::path::Path::new(&path)).unwrap();
        let (shows, _) = asset_cache::body_shows::bake(std::path::Path::new(&root)).unwrap();
        let shows = std::sync::Arc::new(shows);
        let gpu = renderer::Headless::new().expect("body shows proof requires a GPU");
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        // `FFXI_MOUNT_PROOF_ZONE` draws the mount of that zone (a past
        // area's armoured chocobo with `FFXI_MOUNT_PAST`).
        let zone = std::env::var("FFXI_MOUNT_PROOF_ZONE")
            .ok()
            .and_then(|z| z.parse().ok())
            .unwrap_or(0);
        let chocobo = asset_cache::creature::Creature::load_owned_mount(
            std::path::Path::new(&root),
            asset_cache::creature::mount_of_the_past(zone),
        )
        .unwrap();
        // The mount is sized by the seat of the still clip, as in play.
        let seat = std::cell::Cell::new(None::<f32>);
        use crate::chocobo_ride::{MountClip, MountPose};
        let render = |p: &Playback, mount: Option<MountPose>, file: &str| {
            let body = p.mesh().unwrap();
            let mut scene = renderer::mesh::MeshRenderer::new(&gpu.device, format);
            let mut actor = renderer::mesh::MeshRenderer::new(&gpu.device, format);
            actor.upload_dynamic(&gpu.device, &gpu.queue, &body);
            actor
                .attach_surface(&gpu.device, &gpu.queue, &body, &p.surface().unwrap())
                .unwrap();
            let mut bird = renderer::mesh::MeshRenderer::new(&gpu.device, format);
            let rig = &chocobo;
            let scale = 1.;
            let drawn = mount.map(|pose| {
                let clip = crate::chocobo_ride::mount_clip(true, pose, |t| rig.tagged(t).is_some())
                    .expect("a mount clip");
                let (period, rate) = match clip {
                    MountClip::Slot(m) => (rig.period(m).unwrap(), 0.5),
                    MountClip::Tag(t) => (
                        rig.tagged_period(t).unwrap(),
                        rig.tagged_frames_per_tick(t).unwrap(),
                    ),
                };
                // In step with the rider, as the game draws it.
                let frame = match pose {
                    MountPose::GetOff(ticks) => {
                        crate::chocobo_ride::get_off_frame(ticks, rate, period)
                            .expect("still getting off")
                    }
                    MountPose::Ride(..) => p
                        .ride_phase()
                        .map_or(0., |phase| (phase * period).floor())
                        .min(period - 1.),
                };
                let mesh = match clip {
                    MountClip::Slot(m) => rig.mesh(m, frame).unwrap(),
                    MountClip::Tag(t) => rig
                        .tagged_mesh(t, frame, matches!(pose, MountPose::Ride(..)))
                        .unwrap(),
                };
                bird.upload_dynamic(&gpu.device, &gpu.queue, &mesh);
                bird.attach_surface(&gpu.device, &gpu.queue, &mesh, &rig.surface().unwrap())
                    .unwrap();
                let height = rig
                    .mesh(asset_cache::creature::Motion::Idle, 0.)
                    .unwrap()
                    .bounds()
                    .unwrap()
                    .size()[1]
                    * scale;
                let fitted = seat
                    .get()
                    .map_or(1., |hips| crate::chocobo_ride::fit(hips, height));
                bird.set_model(glam::Mat4::from_scale(glam::Vec3::splat(scale * fitted)));
            });
            let center = glam::Vec3::new(0., 0.9, 0.);
            let radius = 2.6;
            let fov = std::f32::consts::FRAC_PI_4;
            let eye =
                center + glam::Vec3::new(1., 0.25, 0.45).normalize() * (radius / (fov * 0.5).sin());
            let vp = renderer::perspective(fov, 1., radius * 0.01, radius * 8.)
                * glam::Mat4::look_at_rh(eye, center, glam::Vec3::Y);
            let mut refs = vec![&mut actor];
            if drawn.is_some() {
                refs.push(&mut bird);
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
        let mut frames = 0;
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
            p.install_body_shows(Some(&shows));
            let tick = 1. / 60.;
            for _ in 0..10 {
                p.update(false, true, tick).unwrap();
            }
            let key = format!("{:?}", p.look_race()).to_lowercase();
            render(&p, None, &format!("{key}-0-standing.png"));
            for t in 0..300 {
                p.set_ride(None, 1.);
                p.set_body_show(Some(ShowPose {
                    show: Show::SitDown,
                    ticks: t as f32,
                }));
                p.update(false, true, tick).unwrap();
            }
            render(&p, None, &format!("{key}-1-seated.png"));
            for _ in 0..60 {
                p.set_ride(None, 1.);
                p.set_body_show(None);
                p.update(false, true, tick).unwrap();
            }
            for _ in 0..200 {
                p.set_ride(Some(Ride::Still), 1.);
                p.update(false, true, tick).unwrap();
            }
            let (still, hips) = p.ride_seat().expect("a settled riding clip");
            assert!(still && hips > 1., "{key}: hips {hips}");
            seat.set(Some(hips));
            let ride = |r| Some(MountPose::Ride(r, None));
            render(&p, ride(Ride::Still), &format!("{key}-2-riding-still.png"));
            for _ in 0..200 {
                p.set_ride(Some(Ride::Run), 1.);
                p.update(false, true, tick).unwrap();
            }
            render(&p, ride(Ride::Run), &format!("{key}-3-riding-run.png"));
            // The same clip a third and two thirds of a stride on.
            for label in ["3b", "3c"] {
                for _ in 0..7 {
                    p.set_ride(Some(Ride::Run), 1.);
                    p.update(false, true, tick).unwrap();
                }
                render(
                    &p,
                    ride(Ride::Run),
                    &format!("{key}-{label}-riding-run.png"),
                );
            }
            for (r, label) in [
                (Ride::Walk, "3d-riding-walk"),
                (Ride::Back, "3e-riding-back"),
            ] {
                for _ in 0..200 {
                    p.set_ride(Some(r), 1.);
                    p.update(false, true, tick).unwrap();
                }
                assert_eq!(p.action_motion().map(|m| m.0), Some(r.family()), "{key}");
                render(&p, ride(r), &format!("{key}-{label}.png"));
            }
            // Getting off: the rider's and the mount's own clips, half way.
            for t in 0..50 {
                p.set_ride(None, 1.);
                p.set_body_show(Some(ShowPose {
                    show: Show::GetOff,
                    ticks: t as f32,
                }));
                p.update(false, true, tick).unwrap();
            }
            render(
                &p,
                Some(MountPose::GetOff(50.)),
                &format!("{key}-3f-getting-off.png"),
            );
            for _ in 0..300 {
                p.set_ride(None, 1.);
                p.set_body_show(None);
                p.update(false, true, tick).unwrap();
            }
            for t in 0..300 {
                p.set_ride(None, 1.);
                p.set_body_show(Some(ShowPose {
                    show: Show::Craft,
                    ticks: t as f32,
                }));
                p.update(false, true, tick).unwrap();
            }
            render(&p, None, &format!("{key}-4-crafting.png"));
            frames += 10;
        }
        assert!(frames >= 70, "{frames} frames");
    }

    /// The default Hume male's authored clips cannot take the routines:
    /// it asks for its original-clip presentation while one is wanted and
    /// returns to its own body after.
    #[test]
    fn the_authored_hume_male_sits_on_its_presentation_and_returns() {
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
        let (shows, _) = asset_cache::body_shows::bake(root).unwrap();
        p.install_body_shows(Some(&std::sync::Arc::new(shows)));
        assert_eq!(p.fishing_body_switch(), None);
        // It can ride and craft before the switch is made.
        assert!(p.can_ride());
        assert_eq!(p.craft_times(), Some((52, 56)));
        let pose = |ticks| {
            Some(ShowPose {
                show: Show::SitDown,
                ticks,
            })
        };
        p.set_body_show(pose(0.));
        assert_eq!(p.fishing_body_switch(), Some(true));
        p.switch_fishing_body(true).unwrap();
        assert!(p.character.is_original());
        assert_eq!(p.fishing_body_switch(), None);
        for t in 0..300 {
            p.set_body_show(pose(t as f32));
            p.update(false, true, 1. / 60.).unwrap();
        }
        assert_eq!(p.action_motion().map(|m| m.0), Some(*b"si1"));
        p.mesh().unwrap();
        p.set_body_show(None);
        assert_eq!(p.fishing_body_switch(), Some(false));
        p.switch_fishing_body(false).unwrap();
        assert!(!p.character.is_original() && p.fishing_body_switch().is_none());
        p.update(false, true, 1. / 60.).unwrap();
        p.mesh().unwrap();
    }

    #[test]
    fn the_sit_emotes_map_onto_the_bodys_two_routines() {
        let at = |kind, elapsed| sit_pose(Some(Active { kind, elapsed }));
        assert_eq!(
            at(Kind::SitDown, 30),
            Some(ShowPose {
                show: Show::SitDown,
                ticks: 30.
            })
        );
        // The seated loop continues the same routine past its first step.
        assert_eq!(
            at(Kind::SitHold, 40),
            Some(ShowPose {
                show: Show::SitDown,
                ticks: 160.
            })
        );
        assert_eq!(
            at(Kind::SitUp, 5),
            Some(ShowPose {
                show: Show::SitUp,
                ticks: 5.
            })
        );
        assert_eq!(at(Kind::ChairSit, 5), None);
        assert_eq!(sit_pose(None), None);
    }
}
