//! Explicit selected-weather ownership and native transition counters.
mod checkpoint;
#[cfg(feature = "lightning-owned-probe")]
pub mod lightning_probe;
use super::Effects;
use crate::original_emote_particle::{
    weather::{Camera, DrawGroup, WeatherSimulation},
    Draw, Particles,
};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Selection {
    pub area: u16,
    pub tag: [u8; 4],
    pub source: u64,
}
impl Selection {
    pub fn identity(self) -> u64 {
        let mut bytes = self.area.to_le_bytes().to_vec();
        bytes.extend(self.tag);
        bytes.extend(self.source.to_le_bytes());
        world_core::area::fingerprint(&bytes)
    }
}
#[derive(Clone, Debug)]
struct Owner {
    selection: Selection,
    start: u64,
    total: u64,
    remaining: u64,
    set: Arc<Particles>,
    simulation: WeatherSimulation,
    /// re731: the folder's programs and their running tasks. Not part of a
    /// checkpoint: a restored owner restarts its programs.
    audio: Option<Arc<super::audio::FolderAudio>>,
    scheduler: super::audio::Scheduler,
}
/// re731: a weather owner's sound request. `owner` is the owner's identity
/// (its selection identity and start tick), stable while it lives.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AudioEvent {
    /// A program's op 0x60: play the wave once, non-positional.
    Once { owner: u64, wave: u32 },
    /// A sound particle started (source-space position).
    Start {
        owner: u64,
        particle: u32,
        wave: u32,
        position: [f32; 3],
    },
    Stop {
        owner: u64,
        particle: u32,
        total: f32,
    },
}
impl Owner {
    fn identity(&self) -> u64 {
        self.selection.identity() ^ self.start.rotate_left(17)
    }
}
/// Retained state includes every live owner's simulation, PRNG, birth camera
/// frames and remaining transition counter. Clone is exact; host disk framing
/// must retain this state before cold-resume fidelity can be claimed.
#[derive(Clone, Debug, Default)]
pub struct Owners {
    owners: Vec<Owner>,
    tick: Option<u64>,
    /// re731: sound requests since the last [`Owners::drain_audio`].
    events: Vec<AudioEvent>,
}
#[derive(Clone, Debug)]
pub struct Frame {
    pub resource: u64,
    /// Validated owner selection; absent for standalone diagnostic frames.
    pub selection: Option<Selection>,
    pub particles: Arc<Particles>,
    pub draws: Vec<Draw>,
    pub groups: Vec<DrawGroup>,
}
impl Frame {
    pub fn validate_groups(&self) -> Result<(), String> {
        if self
            .selection
            .is_some_and(|selection| selection.identity() != self.resource)
        {
            return Err("weather callback selection/resource differs".into());
        }
        let mut end = 0;
        let mut ids = std::collections::BTreeSet::new();
        if self.groups.len() > crate::original_emote_particle::MAX_PARTICLES
            || self.draws.len() > crate::original_emote_particle::weather::MAX_WEATHER_QUADS
        {
            return Err("weather callback group capacity".into());
        }
        for g in &self.groups {
            if g.range.start != end
                || g.range.end <= end
                || g.range.end > self.draws.len()
                || !g.key.is_finite()
                || !ids.insert(g.particle)
            {
                return Err("invalid weather callback group range/key".into());
            }
            let first = self.draws[g.range.start];
            if self
                .particles
                .generators()
                .get(first.generator)
                .and_then(|g| g.visual())
                != Some(first.visual)
            {
                return Err("weather callback generator/visual differs".into());
            }
            let v = self
                .particles
                .visuals()
                .get(first.visual)
                .ok_or("missing callback visual")?;
            if self.draws[g.range.clone()].iter().any(|d| {
                d.visual != first.visual
                    || d.generator != first.generator
                    || d.blend != first.blend
                    || d.depth_write != first.depth_write
                    || d.mmb_bit28 != first.mmb_bit28
            }) || v.kind().is_mmb() && g.range.len() != 1
            {
                return Err("weather callback mixes immutable particle materials".into());
            }
            end = g.range.end;
        }
        if end != self.draws.len() {
            return Err("weather callback groups omit source draws".into());
        }
        Ok(())
    }
    /// re738: remove the screen-space flare draws (kind 0x39) and return
    /// them in callback order; the rest keep their groups.
    pub fn take_flares(&mut self) -> Result<Vec<Draw>, String> {
        self.validate_groups()?;
        let flare = |g: &DrawGroup, draws: &[Draw]| {
            self.particles.visuals()[draws[g.range.start].visual].kind()
                == crate::original_emote_particle::VisualKind::Flare
        };
        let mut flares = Vec::new();
        let mut draws = Vec::new();
        let mut groups = Vec::new();
        for g in &self.groups {
            if flare(g, &self.draws) {
                flares.extend_from_slice(&self.draws[g.range.clone()]);
            } else {
                let start = draws.len();
                draws.extend_from_slice(&self.draws[g.range.clone()]);
                groups.push(DrawGroup {
                    particle: g.particle,
                    range: start..draws.len(),
                    key: g.key,
                });
            }
        }
        self.draws = draws;
        self.groups = groups;
        Ok(flares)
    }
    pub fn retain_kind(
        &mut self,
        kind: crate::original_emote_particle::VisualKind,
    ) -> Result<(), String> {
        self.validate_groups()?;
        let mut draws = Vec::new();
        let mut groups = Vec::new();
        for g in &self.groups {
            let v = self.particles.visuals()[self.draws[g.range.start].visual].kind();
            if if kind == crate::original_emote_particle::VisualKind::Mesh {
                v.is_mesh()
            } else {
                v == kind
            } {
                let start = draws.len();
                draws.extend_from_slice(&self.draws[g.range.clone()]);
                groups.push(DrawGroup {
                    particle: g.particle,
                    range: start..draws.len(),
                    key: g.key,
                });
            }
        }
        self.draws = draws;
        self.groups = groups;
        Ok(())
    }
}
impl Owners {
    pub fn extended_state(&self) -> bool {
        self.owners.iter().any(|o| o.simulation.extended_state())
    }
    /// Scalar ownership only; lighting preview never clones particle populations.
    pub fn counters(&self) -> Vec<(Selection, u64, u64, u64)> {
        self.owners
            .iter()
            .map(|o| (o.selection, o.start, o.total, o.remaining))
            .collect()
    }
    pub fn tick(&self) -> Option<u64> {
        self.tick
    }
    pub fn selected(&self) -> Option<Selection> {
        self.owners.last().map(|o| o.selection)
    }
    pub fn owner_count(&self) -> usize {
        self.owners.len()
    }
    pub fn live_particles(&self) -> usize {
        self.owners
            .iter()
            .map(|o| o.simulation.live_particles())
            .sum()
    }
    pub fn retained_quads(&self) -> usize {
        self.owners
            .iter()
            .map(|owner| owner.simulation.retained_quads())
            .sum()
    }
    pub fn retained_kind(&self, kind: crate::original_emote_particle::VisualKind) -> usize {
        self.owners
            .iter()
            .map(|o| o.simulation.retained_kind(kind))
            .sum()
    }
    pub fn clear(&mut self) {
        self.owners.clear();
        self.tick = None;
        self.events.clear();
    }
    /// re731: the sound requests since the last call, in order.
    pub fn drain_audio(&mut self) -> Vec<AudioEvent> {
        std::mem::take(&mut self.events)
    }
    /// re731: live owner identities (a voice whose owner is gone stops).
    pub fn identities(&self) -> Vec<u64> {
        self.owners.iter().map(Owner::identity).collect()
    }
    /// re731: the live sound particles' source-space positions by owner.
    pub fn sound_positions(&self) -> Vec<(u64, u32, [f32; 3])> {
        self.owners
            .iter()
            .flat_map(|o| {
                let id = o.identity();
                o.simulation
                    .sound_positions()
                    .into_iter()
                    .map(move |(p, at)| (id, p, at))
            })
            .collect()
    }
    /// The live sound particles' levels (volume and range) by owner.
    pub fn sound_levels(&self) -> Vec<(u64, u32, crate::original_emote_particle::SoundLevel)> {
        self.owners
            .iter()
            .flat_map(|o| {
                let id = o.identity();
                o.simulation
                    .sound_levels()
                    .into_iter()
                    .map(move |(p, level)| (id, p, level))
            })
            .collect()
    }
    /// re731: a voice the presenter could not start ends its particle.
    pub fn finish_sound(&mut self, owner: u64, particle: u32) {
        if let Some(o) = self.owners.iter_mut().find(|o| o.identity() == owner) {
            o.simulation.finish_sound_particle(particle);
        }
    }
    /// re731: running program tasks of the newest owner.
    pub fn program_tasks(&self) -> usize {
        self.owners.last().map_or(0, |o| o.scheduler.tasks())
    }
    /// Op77 supplies duration0. Timed environment changes must pass their
    /// explicit native duration; there is no invented default transition time.
    #[allow(clippy::too_many_arguments)]
    pub fn select(
        &mut self,
        selection: Selection,
        effects: Option<&Effects>,
        tick: u64,
        duration: u64,
        camera: Camera,
        light: Option<[f32; 3]>,
    ) -> Result<bool, String> {
        self.select_at(selection, effects, tick, duration, camera, light, 0.)
    }
    #[allow(clippy::too_many_arguments)]
    pub fn select_at(
        &mut self,
        selection: Selection,
        effects: Option<&Effects>,
        tick: u64,
        duration: u64,
        camera: Camera,
        light: Option<[f32; 3]>,
        day_phase: f32,
    ) -> Result<bool, String> {
        self.select_with_audio(
            selection, effects, None, tick, duration, camera, light, day_phase,
        )
    }
    /// re731: [`Self::select_at`] with the folder's sound programs, whose
    /// auto-start programs start with the new owner.
    #[allow(clippy::too_many_arguments)]
    pub fn select_with_audio(
        &mut self,
        selection: Selection,
        effects: Option<&Effects>,
        audio: Option<Arc<super::audio::FolderAudio>>,
        tick: u64,
        duration: u64,
        camera: Camera,
        light: Option<[f32; 3]>,
        day_phase: f32,
    ) -> Result<bool, String> {
        if self.selected() == Some(selection) {
            self.advance_to_at(tick, camera, light, day_phase)?;
            return Ok(false);
        }
        let replace = self
            .selected()
            .is_some_and(|old| old.area != selection.area)
            || duration == 0;
        if !replace && self.owners.len() >= 32 {
            return Err("weather transition owner capacity reached".into());
        }
        if let Some(effects) = effects {
            effects.validate()?;
        }
        let set = Arc::new(effects.map_or_else(Particles::default, |e| e.particles.clone()));
        let direct = effects.map_or(&[][..], |e| e.direct.as_slice());
        let simulation = WeatherSimulation::new(set.clone(), direct, selection.identity() ^ tick)?;
        self.advance_to_at(tick, camera, light, day_phase)?;
        if replace {
            self.owners.clear();
        }
        if let Some(audio) = &audio {
            audio.validate(set.generators().len())?;
        }
        let scheduler = audio
            .as_deref()
            .map(super::audio::Scheduler::start)
            .unwrap_or_default();
        self.owners.push(Owner {
            selection,
            start: tick,
            total: duration,
            remaining: duration,
            set,
            simulation,
            audio,
            scheduler,
        });
        self.tick = Some(tick);
        Ok(true)
    }
    pub fn advance_to(
        &mut self,
        tick: u64,
        camera: Camera,
        light: Option<[f32; 3]>,
    ) -> Result<(), String> {
        self.advance_to_at(tick, camera, light, 0.)
    }
    pub fn advance_to_at(
        &mut self,
        tick: u64,
        camera: Camera,
        light: Option<[f32; 3]>,
        day_phase: f32,
    ) -> Result<(), String> {
        let Some(mut now) = self.tick else {
            self.tick = Some(tick);
            return Ok(());
        };
        if tick < now {
            return Err("weather requires the checkpoint matching this rewound clock".into());
        }
        while now < tick {
            // Native retirement happens on the update beginning at zero,
            // one boundary after the transition reaches its final coefficient.
            if let Some(cut) = self
                .owners
                .iter()
                .enumerate()
                .rfind(|(i, owner)| *i > 0 && owner.remaining == 0)
                .map(|(i, _)| i)
            {
                self.owners.drain(..cut);
            }
            let clock = (day_phase * super::audio::DAY as f32) as u32 % super::audio::DAY;
            for owner in &mut self.owners {
                let elapsed = now + 1 - owner.start;
                let elapsed =
                    u32::try_from(elapsed).map_err(|_| "weather emitter clock exceedsu32")?;
                let identity = owner.identity();
                owner.simulation.set_calendar(now + 1, day_phase);
                if let Some(audio) = owner.audio.clone() {
                    let mut actions = Vec::new();
                    owner.scheduler.tick(&audio, clock, &mut actions);
                    for action in actions {
                        match action {
                            super::audio::Action::Launch(g) => owner.simulation.launch(g)?,
                            super::audio::Action::Sound(wave) => {
                                self.events.push(AudioEvent::Once {
                                    owner: identity,
                                    wave,
                                })
                            }
                        }
                    }
                }
                owner
                    .simulation
                    .advance_to_at(elapsed, camera, light, day_phase)?;
                for event in owner.simulation.drain_sound_events() {
                    self.events.push(match event {
                        crate::original_emote_particle::SoundEvent::Start {
                            particle,
                            wave,
                            position,
                            ..
                        } => AudioEvent::Start {
                            owner: identity,
                            particle,
                            wave,
                            position,
                        },
                        crate::original_emote_particle::SoundEvent::Stop {
                            particle,
                            total,
                            ..
                        } => AudioEvent::Stop {
                            owner: identity,
                            particle,
                            total,
                        },
                    });
                }
                owner.remaining = owner.remaining.saturating_sub(25);
            }
            if self.events.len() > 4096 {
                // Nobody drains (no audio): keep the newest requests only.
                let excess = self.events.len() - 4096;
                self.events.drain(..excess);
            }
            now += 1;
        }
        self.tick = Some(tick);
        Ok(())
    }
    /// Older owners draw with complementary coefficients; rapid changes keep
    /// the entire retained predecessor chain until its native retirement.
    pub fn weights(&self) -> Vec<(Selection, f32)> {
        let mut remaining = 1.;
        let mut weights = Vec::with_capacity(self.owners.len());
        for (index, owner) in self.owners.iter().enumerate().rev() {
            let coefficient = if index == 0 || owner.total == 0 {
                1.
            } else {
                1. - owner.remaining as f32 / owner.total as f32
            };
            weights.push((owner.selection, remaining * coefficient));
            remaining *= 1. - coefficient;
        }
        weights.reverse();
        weights
    }
    /// re738: every owner's latest screen-flash contributions (update 0x60)
    /// and the camera they were prepared with.
    pub fn screen_flashes(&self) -> Vec<crate::original_emote_particle::weather::ScreenFlash> {
        self.owners
            .iter()
            .flat_map(|owner| owner.simulation.screen_flashes().iter().copied())
            .collect()
    }
    /// The point lights of every owner's light particles (kind 0x47), in
    /// source space, each with its generator's name. ENGINE: a light's
    /// strength is scaled by its owner's weight, as the owner's draws fade
    /// through a weather change.
    pub fn lights(&self) -> Vec<([u8; 4], crate::original_emote_particle::ParticleLight)> {
        self.owners
            .iter()
            .zip(self.weights())
            .flat_map(|(owner, (_, weight))| {
                owner
                    .simulation
                    .lights()
                    .into_iter()
                    .filter_map(move |mut light| {
                        light.strength *= weight;
                        let name = owner.set.generators().get(light.generator)?.name();
                        (light.strength > 0.).then_some((name, light))
                    })
            })
            .collect()
    }
    pub fn frames(&self, camera: Camera) -> Result<Vec<Frame>, String> {
        self.owners
            .iter()
            .zip(self.weights())
            .map(|(owner, (_, opacity))| {
                let (draws, groups) = owner.simulation.draws_grouped(camera, opacity)?;
                Ok(Frame {
                    resource: owner.selection.identity(),
                    selection: Some(owner.selection),
                    particles: owner.set.clone(),
                    draws,
                    groups,
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Mat4;
    fn camera() -> Camera {
        Camera {
            view: Mat4::IDENTITY,
            distance: 100.,
        }
    }
    fn selection(tag: [u8; 4]) -> Selection {
        Selection {
            area: 109,
            tag,
            source: 1,
        }
    }
    #[test]
    fn weather_owner_runs_its_folder_programs_deterministically() {
        use super::super::audio::{Command, FolderAudio, Op, Program};
        let set = crate::original_emote_particle::weather::tests::rain();
        let effects = Effects {
            source: 1,
            particles: (*set).clone(),
            direct: vec![0],
            diagnostics: vec![],
        };
        let wait = |op| Command { op, wait: 0 };
        // A whole-day window repeating every game hour: strike and thunder.
        let audio = Arc::new(FolderAudio {
            programs: vec![Program {
                name: *b"s000",
                auto: true,
                commands: vec![
                    wait(Op::Wait),
                    wait(Op::Window {
                        start: 0,
                        end: 0,
                        period: 216_000,
                        window: 3_600,
                    }),
                    Command {
                        op: Op::Launch(0),
                        wait: 10,
                    },
                    wait(Op::Sound(2269)),
                    wait(Op::Wait),
                ],
            }],
            ..Default::default()
        });
        let run = || {
            let mut owners = Owners::default();
            owners
                .select_with_audio(
                    selection(*b"thdr"),
                    Some(&effects),
                    Some(audio.clone()),
                    0,
                    0,
                    camera(),
                    None,
                    0.25,
                )
                .unwrap();
            let mut heard = Vec::new();
            for tick in 1..=(2 * 216_000 / 25 + 10) {
                owners.advance_to_at(tick, camera(), None, 0.25).unwrap();
                heard.extend(
                    owners
                        .drain_audio()
                        .into_iter()
                        .filter(|e| matches!(e, AudioEvent::Once { .. }))
                        .map(|_| tick),
                );
            }
            heard
        };
        let heard = run();
        // The clock is held at 06:00 here, so the window phase is fixed and
        // the program strikes once per real game hour of ticks.
        // The strike launches on the first tick; its sound follows the
        // 10-unit wait on the next tick, then once per period.
        assert_eq!(heard, vec![2, 2 + 8_640, 2 + 2 * 8_640], "strikes");
        assert_eq!(run(), heard, "same start, same thunder");
    }
    #[test]
    fn weather_owner_same_tag_preserves_seed_and_transition_retirement_boundary() {
        let mut owners = Owners::default();
        assert!(owners
            .select(selection(*b"rain"), None, 0, 0, camera(), None)
            .unwrap());
        assert!(!owners
            .select(selection(*b"rain"), None, 20, 0, camera(), None)
            .unwrap());
        assert_eq!(owners.owners[0].start, 0);
        owners
            .select(selection(*b"suny"), None, 20, 50, camera(), None)
            .unwrap();
        owners.advance_to(21, camera(), None).unwrap();
        assert_eq!(
            owners.weights(),
            [(selection(*b"rain"), 0.5), (selection(*b"suny"), 0.5)]
        );
        let mut continued = owners.clone();
        owners.advance_to(22, camera(), None).unwrap();
        assert_eq!(
            owners.owner_count(),
            2,
            "predecessor lives through final blend frame"
        );
        owners.advance_to(23, camera(), None).unwrap();
        continued.advance_to(23, camera(), None).unwrap();
        assert_eq!(owners.owner_count(), 1);
        assert_eq!(owners.weights(), continued.weights());
        owners
            .select(selection(*b"rain"), None, 23, 0, camera(), None)
            .unwrap();
        assert_eq!(
            owners.owner_count(),
            1,
            "immediate changehardretirespredecessorchain"
        );
        let elsewhere = Selection {
            area: 111,
            ..selection(*b"snow")
        };
        owners
            .select(elsewhere, None, 23, 500, camera(), None)
            .unwrap();
        assert_eq!(
            owners.owner_count(),
            1,
            "area unload neverblendsoldarearesources"
        );
        owners.clear();
        assert_eq!(owners.owner_count(), 0);
    }
}
