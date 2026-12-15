//! re731: Classic weather sound. One ambient loop per area — the selected
//! weather's time-labelled descriptor (`asset_cache::weather::audio`
//! selection rule) — plus the weather programs' one-shot sounds (thunder)
//! and the weather sound particles (positional). All are ordinary owned
//! voices, so the Master and Voice levels apply (Audio settings,
//! docs/SETTINGS.md).
//!
//! Engine policy (not recovered from the client): a changed ambient loop
//! cross-fades over one second (the client switches its ambient voice when
//! the selection changes); thunder plays non-positional at full gain.
use crate::effects::voices::{Key, Voices};
use crate::music::Bgm;
use asset_cache::weather::{audio as wa, runtime::AudioEvent};
use glam::Vec3;
use std::{collections::BTreeMap, rc::Rc};
use viewer::weather::Weather;

/// Frames (1/60 s) a changed ambient loop fades over.
const FADE: u32 = 60;
/// Owner slot for one-shot program sounds (never orphaned by an owner).
const ONCE_OWNER: u64 = 0;

#[derive(Default)]
pub struct WeatherAudio {
    voices: Voices,
    ambient: Option<Loop>,
    pcm: BTreeMap<u32, Rc<formats::bgw::Music>>,
    once: u32,
    /// Whether anything may still sound (so silence runs once).
    active: bool,
}
struct Loop {
    wave: u32,
    voice: audio::voices::VoiceId,
    age: u32,
}

/// Source space (Y down) to engine world (Y up).
fn world(position: [f32; 3]) -> Vec3 {
    Vec3::new(position[0], -position[1], position[2])
}

impl WeatherAudio {
    fn pcm(&mut self, weather: &Weather, wave: u32) -> Option<Rc<formats::bgw::Music>> {
        if let Some(pcm) = self.pcm.get(&wave) {
            return Some(pcm.clone());
        }
        let pcm = Rc::new(weather.cache().wave_pcm(wave)?);
        if self.pcm.len() >= 24 {
            let first = *self.pcm.keys().next().unwrap();
            self.pcm.remove(&first);
        }
        self.pcm.insert(wave, pcm.clone());
        Some(pcm)
    }
    fn stop_ambient(&mut self, bgm: Option<&Bgm>) {
        if let Some(old) = self.ambient.take() {
            if let Some(bgm) = bgm {
                bgm.stop_voice(old.voice, FADE);
            }
            log::info!("weather sound: ambient wave {} stops", old.wave);
        }
    }
    /// Start, move and stop the weather's voices for this frame. `indoor` is
    /// the listener's indoor state (the client's `indo` sounds); the engine
    /// has no roof query yet, so the caller passes `false`.
    pub fn service(
        &mut self,
        weather: &mut Weather,
        area: u16,
        day_phase: f32,
        eye: Vec3,
        indoor: bool,
        bgm: Option<&Bgm>,
    ) {
        let events = weather.drain_audio();
        let Some(bgm) = bgm else {
            self.silence(None);
            return;
        };
        self.active = true;
        let wanted = weather.selected_tag().and_then(|tag| {
            let folder = weather.cache().audio.folders.get(&area)?.get(&tag)?;
            let now = (day_phase.clamp(0., 1.) * wa::DAY as f32) as u32 % wa::DAY;
            wa::select_ambient(&folder.ambient, now, indoor, folder.has_indoor)
        });
        if self.ambient.as_ref().map(|a| a.wave) != wanted {
            self.stop_ambient(Some(bgm));
            if let Some(wave) = wanted {
                if let Some(pcm) = self.pcm(weather, wave) {
                    if let Some(voice) = bgm.play_voice(&pcm, 0.) {
                        log::info!("weather sound: ambient wave {wave} loops (area {area})");
                        self.ambient = Some(Loop {
                            wave,
                            voice,
                            age: 0,
                        });
                    }
                }
            }
        }
        if let Some(ambient) = &mut self.ambient {
            if ambient.age < FADE {
                ambient.age += 1;
                bgm.voice_gain(ambient.voice, ambient.age as f32 / FADE as f32);
            }
        }
        for event in events {
            match event {
                AudioEvent::Once { wave, .. } => {
                    self.once = self.once.wrapping_add(1);
                    let key: Key = (ONCE_OWNER, 1, self.once);
                    let pcm = self.pcm(weather, wave);
                    if self.voices.start_nonspatial(key, pcm.as_deref(), Some(bgm)) {
                        log::info!("weather sound: thunder wave {wave} (area {area})");
                    }
                }
                AudioEvent::Start {
                    owner,
                    particle,
                    wave,
                    position,
                } => {
                    let pcm = self.pcm(weather, wave);
                    let key: Key = (owner, 0, particle);
                    if self
                        .voices
                        .start(key, pcm.as_deref(), world(position), eye, Some(bgm))
                    {
                        log::info!("weather sound: generator wave {wave} (area {area})");
                    } else {
                        weather.finish_sound(owner, particle);
                    }
                }
                AudioEvent::Stop {
                    owner,
                    particle,
                    total,
                } => self.voices.stop((owner, 0, particle), total),
            }
        }
        for (owner, particle, position) in weather.sound_positions() {
            self.voices.position((owner, 0, particle), world(position));
        }
        for (owner, particle, level) in weather.sound_levels() {
            self.voices.level((owner, 0, particle), level);
        }
        let mut owners: Vec<(u64, usize)> = weather
            .owner_identities()
            .into_iter()
            .map(|o| (o, 0))
            .collect();
        owners.push((ONCE_OWNER, 1));
        for (owner, _, particle) in self.voices.refresh(Some(bgm), eye, &owners) {
            weather.finish_sound(owner, particle);
        }
    }
    /// Stop every weather voice (Off/Modern, no presenter, no audio).
    pub fn silence(&mut self, bgm: Option<&Bgm>) {
        if !self.active {
            return;
        }
        self.active = false;
        self.stop_ambient(bgm);
        let _ = self.voices.refresh(bgm, Vec3::ZERO, &[]);
    }
}
