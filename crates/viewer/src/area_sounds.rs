//! The sounds of the area itself (`FFXI_AREA_SOUNDS`,
//! `asset_cache::area_sounds`): waterfalls, rivers, fires, bells, birds. Each
//! source runs its own program (range, hours, how often) and is heard from
//! its place.
use crate::effects::voices::{Key, Voices};
use crate::music::Bgm;
use asset_cache::{
    area_sounds::AreaSounds,
    original_emote_particle::{
        weather::{Camera, WeatherSimulation},
        SoundEvent, SoundLevel,
    },
};
use glam::{Mat4, Vec3};
use std::{collections::HashMap, sync::Arc};

/// The voices' owner (the particle ids tell the sources apart).
const OWNER: (u64, usize) = (1, 2);
/// Frames a sound fades over as the listener leaves its range.
const FADE: f32 = 20.;
/// Frames to catch up at most after a pause.
const CATCH_UP: u32 = 6;

pub struct AreaVoices {
    set: AreaSounds,
    area: Option<u16>,
    /// The world tick of the last frame.
    last: u64,
    simulation: Option<WeatherSimulation>,
    voices: Voices,
    decoded: HashMap<u32, Option<formats::bgw::Music>>,
}

/// Engine world (y up) to source space (y down) and back.
fn flip(p: Vec3) -> Vec3 {
    Vec3::new(p.x, -p.y, p.z)
}

impl AreaVoices {
    /// Without the variable (or with a bad cache) the areas stay silent.
    pub fn from_environment() -> Option<Self> {
        let path = std::env::var_os("FFXI_AREA_SOUNDS")?;
        match asset_cache::area_sounds::read(std::path::Path::new(&path)) {
            Ok(set) => {
                let (areas, waves) = set.counts();
                log::info!("owned area sounds: {areas} areas, {waves} waves");
                Some(Self {
                    set,
                    area: None,
                    last: 0,
                    simulation: None,
                    voices: Voices::default(),
                    decoded: HashMap::new(),
                })
            }
            Err(error) => {
                log::warn!("area sounds unavailable ({error}); silent areas");
                None
            }
        }
    }
    fn enter(&mut self, area: u16) {
        self.area = Some(area);
        self.decoded.clear();
        self.simulation = self.set.area(area).and_then(|sounds| {
            let sounds = sounds.and_then(|s| {
                WeatherSimulation::new(Arc::new(s.particles), &s.direct, u64::from(area) + 1)
            });
            match sounds {
                Ok(simulation) => Some(simulation),
                Err(error) => {
                    log::warn!("sounds of area {area}: {error}");
                    None
                }
            }
        });
    }
    /// The frame at world tick `ticks` of `area`, heard from `eye` at `day_phase`
    /// (0 to 1).
    pub fn service(&mut self, area: u16, day_phase: f32, eye: Vec3, ticks: u64, bgm: Option<&Bgm>) {
        if self.area != Some(area) {
            self.silence(bgm);
            self.enter(area);
        }
        let frames = ticks.saturating_sub(self.last).min(u64::from(CATCH_UP)) as u32;
        self.last = ticks;
        let Some(simulation) = &mut self.simulation else {
            let _ = self.voices.refresh(bgm, eye, &[]);
            return;
        };
        let camera = Camera {
            view: Mat4::from_translation(-flip(eye)),
            distance: 1000.,
        };
        let tick = simulation.tick() + frames;
        if let Err(error) = simulation.advance_to_at(tick, camera, None, day_phase.clamp(0., 1.)) {
            log::warn!("sounds of area {area}: {error}");
            self.simulation = None;
            return;
        }
        let levels: HashMap<u32, SoundLevel> = simulation.sound_levels().into_iter().collect();
        let heard = |particle: u32, at: Vec3| {
            levels
                .get(&particle)
                .is_none_or(|l| l.gain(eye, at).unwrap_or(l.factor()) > 0.)
        };
        for event in simulation.drain_sound_events() {
            match event {
                SoundEvent::Start {
                    particle,
                    wave,
                    position,
                    ..
                } => {
                    let at = flip(position.into());
                    // One out of range ends at once: a lasting source tries
                    // again, a passing one waits for its next time.
                    let started = heard(particle, at) && {
                        let set = &self.set;
                        let pcm = self
                            .decoded
                            .entry(wave)
                            .or_insert_with(|| set.pcm(wave))
                            .as_ref();
                        let key: Key = (OWNER.0, OWNER.1, particle);
                        self.voices.start(key, pcm, at, eye, bgm)
                    };
                    if !started {
                        simulation.finish_sound_particle(particle);
                    }
                }
                SoundEvent::Stop {
                    particle, total, ..
                } => self.voices.stop((OWNER.0, OWNER.1, particle), total),
            }
        }
        for (particle, position) in simulation.sound_positions() {
            let key: Key = (OWNER.0, OWNER.1, particle);
            let at = flip(position.into());
            self.voices.position(key, at);
            if let Some(level) = levels.get(&particle) {
                self.voices.level(key, *level);
            }
            if !heard(particle, at) {
                self.voices.stop(key, FADE);
            }
        }
        for (_, _, particle) in self.voices.refresh(bgm, eye, &[OWNER]) {
            simulation.finish_sound_particle(particle);
        }
    }
    /// Stop every sound (no area on the screen).
    pub fn silence(&mut self, bgm: Option<&Bgm>) {
        self.area = None;
        self.simulation = None;
        let _ = self.voices.refresh(bgm, Vec3::ZERO, &[]);
    }
}
