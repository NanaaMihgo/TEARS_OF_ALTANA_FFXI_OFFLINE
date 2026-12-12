//! The ground sit and the rider's clips on an original-clip body
//! ([`asset_cache::body_shows`], `FFXI_BODY_SHOWS`).
//!
//! - **Sit.** The world says which routine shows and how long it has
//!   played ([`ShowPose`]); each routine step plays through the body's
//!   action clip slot, as the fishing routines do, so it blends in and
//!   back to the stance over its own op 0x05 words. The seated loop holds
//!   while the sit lasts.
//! - **Ride.** While the world has a ride the body plays its own riding
//!   clip (still, walk or run) as a held loop on the same slot. The clips
//!   lift the hips to the saddle themselves, so the body is drawn at the
//!   mount's place. Getting off plays the `coff` routine.
//!
//! - **Synthesis.** The kneel with the crafting clip, then the stand
//!   (`crate::synth_show`), as two more routines.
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
    /// Whether this body can show the rider's clips (the cache holds its
    /// race and the clips fit its skeleton).
    pub fn can_ride(&self) -> bool {
        self.race_shows().is_some()
    }
    /// The crafting kneel's length before the crafting clip and the
    /// stand's length, when this body can show them.
    pub fn craft_times(&self) -> Option<(u16, u16)> {
        let race = self.race_shows()?;
        Some((
            race.routine(Show::Craft).steps().get(1)?.start(),
            race.routine(Show::Rise).length(),
        ))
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
        let Some(pose) = pose else {
            if matches!(self.shows.playing, Some((Playing::Step(..), ..))) {
                self.end_show();
            }
            return;
        };
        let Some(race) = self.race_shows() else {
            return;
        };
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
        let Some(ride) = ride else {
            if matches!(self.shows.playing, Some((Playing::Ride(_), ..))) {
                self.end_show();
            }
            return;
        };
        let Some(race) = self.race_shows() else {
            return;
        };
        let Some([legs, upper]) = race.ride(ride) else {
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
                let at = (at + advance) % f32::from(duration);
                if let Some(m) = &mut self.motion {
                    m.ticks = at;
                }
                self.shows.playing = Some((k, serial, at));
            }
            _ => {
                let clips = [legs.clone(), upper.clone()];
                self.start_show(key, step, 0., clips);
            }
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
