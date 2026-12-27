//! Voice ownership outlives particle destruction; stops are retried if the
//! bounded backend FIFO is full. Spatial attenuation is explicit engine policy,
//! except for a sound particle whose owner reports its own range ([`Voices::level`]).
use crate::music::Bgm;
use asset_cache::original_emote_particle::SoundLevel;
use audio::voices::VoiceId;
use glam::Vec3;
use std::collections::BTreeMap;
pub type Key = (u64, usize, u32);
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StreamKind {
    Ordinary,
    Fire,
}
#[derive(Clone, PartialEq)]
struct Voice {
    handle: VoiceId,
    stream: u64,
    stop: Option<u32>,
    stopping: bool,
    position: Option<Vec3>,
    kind: StreamKind,
    /// Exact verified cache entry and wave even after the particle has ended.
    resource: Option<(usize, u32)>,
    /// The sound particle's volume and range, when its owner reports one.
    level: Option<SoundLevel>,
}
#[derive(Default)]
pub struct Voices {
    live: BTreeMap<Key, Voice>,
    finished: Vec<Key>,
    submitted: u64,
}
/// A FIFO-fenced worker capture plus the corresponding immutable viewer
/// ownership rows. The host and this owner must remain frozen until resolved.
pub(crate) struct FireCapture {
    ticket: Option<audio::playback::checkpoint::CaptureTicket>,
    rows: BTreeMap<Key, Voice>,
}
pub(crate) struct CapturedFireVoices {
    snapshot: audio::voices::checkpoint::Snapshot,
    rows: BTreeMap<Key, Voice>,
    // The worker stays frozen until the caller commits/aborts the host save.
    // A decoded cold snapshot has no source-worker lease.
    lease: Option<audio::playback::checkpoint::CaptureTicket>,
}
pub(crate) struct FireVoiceStage {
    ticket: crate::music::FireRestoreTicket,
    rows: BTreeMap<Key, Voice>,
}
pub(crate) struct PendingFireVoices {
    pub(crate) worker: crate::music::FireRestore,
    rows: BTreeMap<Key, Voice>,
}
impl CapturedFireVoices {
    /// A serialization/staging view while the caller retains the source
    /// worker lease, including when later optional encoding fails.
    pub(crate) fn detached(&self) -> Self {
        Self {
            snapshot: self.snapshot.clone(),
            rows: self.rows.clone(),
            lease: None,
        }
    }
    pub(crate) fn contains_key(&self, key: Key) -> bool {
        self.rows.contains_key(&key)
    }
    /// Release the warm worker only after its Host save commits or aborts.
    pub(crate) fn release_source(mut self) {
        drop(self.lease.take());
    }
    pub(crate) fn has_retained(&self, key: Key, entry: usize, wave: u32) -> bool {
        self.rows.get(&key).is_some_and(|voice| {
            voice.kind == StreamKind::Fire && voice.resource == Some((entry, wave))
        })
    }
    pub(crate) fn matches_live(&self, voices: &Voices) -> bool {
        self.rows == voices.live
    }
    /// Validate each owner against the detached, cache-bound action/track
    /// census. A finished particle may still own audible queued PCM.
    pub(crate) fn validate_owners(
        &self,
        allowed: &BTreeMap<(u64, usize), usize>,
    ) -> Result<(), String> {
        for (&(instance, track, _), voice) in &self.rows {
            let (entry, _) = voice.resource.ok_or("Fire voice resource missing")?;
            if allowed.get(&(instance, track)) != Some(&entry) {
                return Err("Fire voice owner is not bound to the staged action".into());
            }
        }
        Ok(())
    }
    pub(crate) fn decode(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() < 16 || &bytes[..8] != b"FVOW0001" {
            return Err("invalid Fire voice checkpoint".into());
        }
        let u32at = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
        let n = u32at(8) as usize;
        let count = u32at(12) as usize;
        let end = 16usize.checked_add(n).ok_or("Fire voice extent overflow")?;
        let total = end
            .checked_add(count.checked_mul(52).ok_or("Fire voice row overflow")?)
            .ok_or("Fire voice extent overflow")?;
        if n > 8 * 1024 * 1024 || count > 256 || total != bytes.len() {
            return Err("invalid Fire voice extent".into());
        }
        let snapshot = audio::voices::checkpoint::Snapshot::decode(&bytes[16..end])?;
        let mut rows = BTreeMap::new();
        for i in 0..count {
            let at = end + i * 52;
            let u64at = |p: usize| u64::from_le_bytes(bytes[p..p + 8].try_into().unwrap());
            let instance = u64at(at);
            let track = usize::try_from(u64at(at + 8)).map_err(|_| "Fire voice track overflow")?;
            let particle = u32at(at + 16);
            let handle = VoiceId::from_value(u32at(at + 20))?;
            let entry = u32at(at + 24) as usize;
            let wave = u32at(at + 28);
            let flags = &bytes[at + 32..at + 36];
            let stop_raw = u32at(at + 36);
            if instance == 0
                || flags.iter().any(|v| *v > 1)
                || flags[3] != 0
                || (flags[0] == 0 && stop_raw != 0)
                || (flags[0] != 0 && flags[1] != 0)
            {
                return Err("invalid Fire voice flags".into());
            }
            let position = Vec3::new(
                f32::from_bits(u32at(at + 40)),
                f32::from_bits(u32at(at + 44)),
                f32::from_bits(u32at(at + 48)),
            );
            if !position.is_finite()
                || (flags[2] == 0 && position.to_array().iter().any(|v| v.to_bits() != 0))
            {
                return Err("invalid Fire voice position".into());
            }
            let voice = Voice {
                handle,
                stream: snapshot.stream(),
                stop: (flags[0] != 0).then_some(stop_raw),
                stopping: flags[1] != 0,
                position: (flags[2] != 0).then_some(position),
                kind: StreamKind::Fire,
                resource: Some((entry, wave)),
                level: None,
            };
            if rows.insert((instance, track, particle), voice).is_some() {
                return Err("duplicate Fire voice owner".into());
            }
        }
        let ids: std::collections::BTreeSet<_> = rows.values().map(|v| v.handle).collect();
        let expected: std::collections::BTreeSet<_> = snapshot.voices().map(|(id, _)| id).collect();
        if ids.len() != rows.len() || ids != expected {
            return Err("Fire voice owner census mismatch".into());
        }
        Ok(Self {
            snapshot,
            rows,
            lease: None,
        })
    }
    /// Bounded local-owner metadata plus the worker's independently validated
    /// FIFO snapshot; the enclosing Fire package binds the selected cache.
    pub(crate) fn encode(&self) -> Result<Vec<u8>, String> {
        let snapshot = self.snapshot.encode()?;
        if snapshot.len() > 8 * 1024 * 1024 || self.rows.len() > 256 {
            return Err("Fire voice checkpoint exceeds bounds".into());
        }
        let mut out = b"FVOW0001".to_vec();
        out.extend_from_slice(&(snapshot.len() as u32).to_le_bytes());
        out.extend_from_slice(&(self.rows.len() as u32).to_le_bytes());
        out.extend_from_slice(&snapshot);
        for (&(instance, track, particle), voice) in &self.rows {
            let (entry, wave) = voice.resource.ok_or("Fire voice resource missing")?;
            if voice.kind != StreamKind::Fire || voice.stream != self.snapshot.stream() {
                return Err("Fire voice epoch mismatch".into());
            }
            out.extend_from_slice(&instance.to_le_bytes());
            out.extend_from_slice(
                &u64::try_from(track)
                    .map_err(|_| "Fire track overflow")?
                    .to_le_bytes(),
            );
            out.extend_from_slice(&particle.to_le_bytes());
            out.extend_from_slice(&voice.handle.value().to_le_bytes());
            out.extend_from_slice(
                &u32::try_from(entry)
                    .map_err(|_| "Fire entry overflow")?
                    .to_le_bytes(),
            );
            out.extend_from_slice(&wave.to_le_bytes());
            out.push(u8::from(voice.stop.is_some()));
            out.push(u8::from(voice.stopping));
            out.push(u8::from(voice.position.is_some()));
            out.push(0);
            out.extend_from_slice(&voice.stop.unwrap_or(0).to_le_bytes());
            let p = voice.position.unwrap_or(Vec3::ZERO);
            if !p.is_finite() {
                return Err("invalid Fire voice position".into());
            }
            for v in p.to_array() {
                out.extend_from_slice(&v.to_bits().to_le_bytes());
            }
        }
        Ok(out)
    }
    pub(crate) fn stage(
        self,
        cache: &asset_cache::action_effects::Cache,
        audio: &Bgm,
    ) -> Result<FireVoiceStage, String> {
        if self.lease.is_some() {
            return Err("warm Fire capture cannot be staged before source release".into());
        }
        let mut resources = Vec::with_capacity(self.rows.len());
        for voice in self.rows.values() {
            let (entry, wave) = voice.resource.ok_or("Fire voice resource missing")?;
            let selected = cache
                .entries
                .get(entry)
                .ok_or("Fire voice cache entry missing")?;
            let mut matches = selected.sounds.iter().filter(|s| s.wave == wave);
            let pcm = matches
                .next()
                .ok_or("Fire voice wave missing")?
                .pcm
                .as_ref();
            if matches.next().is_some() {
                return Err("ambiguous Fire voice wave".into());
            }
            pcm.validate().map_err(|e| e.to_string())?;
            let mono = audio::playback::fit(pcm, self.snapshot.rate(), 1);
            resources.push(audio::voices::checkpoint::RestoreResource {
                saved: voice.handle,
                samples: mono.samples,
                loop_start: mono.loop_start,
            });
        }
        let ticket = audio.stage_fire_voices(self.snapshot, resources)?;
        Ok(FireVoiceStage {
            ticket,
            rows: self.rows,
        })
    }
}
impl FireVoiceStage {
    pub(crate) fn try_take(&mut self) -> Result<Option<PendingFireVoices>, String> {
        let Some(worker) = self.ticket.try_take()? else {
            return Ok(None);
        };
        let mapping: BTreeMap<_, _> = worker.mapping().iter().copied().collect();
        let destinations: std::collections::BTreeSet<_> = mapping.values().copied().collect();
        if mapping.len() != self.rows.len() || destinations.len() != mapping.len() {
            return Err("Fire voice remap count mismatch".into());
        }
        let mut rows = self.rows.clone();
        for voice in rows.values_mut() {
            voice.handle = *mapping
                .get(&voice.handle)
                .ok_or("Fire voice remap missing")?;
            voice.stream = worker.stream();
        }
        Ok(Some(PendingFireVoices { worker, rows }))
    }
}
impl PendingFireVoices {
    /// Return a fresh detached owner and its still-uncommitted worker. The
    /// caller publishes both only after the entire candidate validates.
    pub(crate) fn into_parts(self) -> (Voices, crate::music::FireRestore) {
        (
            Voices {
                live: self.rows,
                finished: Vec::new(),
                submitted: 0,
            },
            self.worker,
        )
    }
}
impl FireCapture {
    pub(crate) fn try_take_classified(
        &mut self,
    ) -> Result<Option<CapturedFireVoices>, audio::playback::checkpoint::CaptureFailure> {
        use audio::playback::checkpoint::CaptureFailure;
        let ticket = self
            .ticket
            .as_ref()
            .ok_or_else(|| CaptureFailure::Other("Fire capture already taken".into()))?;
        let Some(snapshot) = ticket.try_take_classified()? else {
            return Ok(None);
        };
        let ids: std::collections::BTreeSet<_> = self.rows.values().map(|v| v.handle).collect();
        let captured: std::collections::BTreeSet<_> = snapshot.voices().map(|(id, _)| id).collect();
        if ids.len() != self.rows.len()
            || ids != captured
            || self.rows.values().any(|v| v.stream != snapshot.stream())
        {
            return Err(CaptureFailure::Other(
                "Fire voice ownership differs from fenced worker snapshot".into(),
            ));
        }
        Ok(Some(CapturedFireVoices {
            snapshot,
            rows: self.rows.clone(),
            lease: self.ticket.take(),
        }))
    }
}
fn gain(eye: Vec3, position: Vec3) -> f32 {
    // Engine-authored smooth distance attenuation; native pan/occlusion unknown.
    (1. / (1. + eye.distance_squared(position) / 400.)).clamp(0., 1.)
}
/// A sound particle's own range (its init op 0x4C) when it has one, else the
/// engine attenuation, times its volume.
fn level_gain(level: Option<SoundLevel>, eye: Vec3, position: Vec3) -> f32 {
    match level {
        None => gain(eye, position),
        Some(level) => level
            .gain(eye, position)
            .unwrap_or_else(|| gain(eye, position) * level.factor()),
    }
}
impl Voices {
    /// Whether any voice owned by this run instance is still live.
    pub(crate) fn has_instance(&self, instance: u64) -> bool {
        self.live.keys().any(|key| key.0 == instance)
    }
    pub(crate) fn begin_fire_checkpoint(&self, audio: &Bgm) -> Result<Option<FireCapture>, String> {
        if self.live.is_empty() {
            return Ok(None);
        }
        if self
            .live
            .values()
            .any(|v| v.kind != StreamKind::Fire || v.resource.is_none())
        {
            return Err("Fire checkpoint has unrelated or unbound voice".into());
        }
        let stream = self.live.values().next().unwrap().stream;
        if self.live.values().any(|v| v.stream != stream) {
            return Err("Fire voices span multiple stream epochs".into());
        }
        let ids: Vec<_> = self.live.values().map(|v| v.handle).collect();
        let ticket = audio.capture_fire_voices(stream, &ids)?;
        Ok(Some(FireCapture {
            ticket: Some(ticket),
            rows: self.live.clone(),
        }))
    }
    /// Cold checkpoints cannot represent backend voice phase or undelivered
    /// completion callbacks. Pending starts remain owned by their callers.
    pub(crate) fn has_uncheckpointed_state(&self) -> bool {
        !self.live.is_empty() || !self.finished.is_empty()
    }
    pub(crate) fn has_live(&self) -> bool {
        !self.live.is_empty()
    }
    pub(crate) fn pending_callbacks(&self) -> &[Key] {
        &self.finished
    }
    pub(crate) fn set_pending_callbacks(&mut self, callbacks: Vec<Key>) -> Result<(), String> {
        if !self.finished.is_empty() || callbacks.len() > 256 {
            return Err("invalid Fire callback destination".into());
        }
        self.finished = callbacks;
        Ok(())
    }
    pub(crate) fn take_pending_callbacks(&mut self) -> Vec<Key> {
        std::mem::take(&mut self.finished)
    }
    /// Retire old-epoch voices without losing ownership when the backend is
    /// absent or its stop queue is full. Old simulation callbacks are dropped
    /// only because their owners have already been retired.
    pub(crate) fn retire_for_restore(&mut self, audio: Option<&Bgm>) -> bool {
        self.finished.clear();
        // Dedicated Fire stream teardown is synchronous and epoch-bound. It
        // discards old queued audio without waiting on a paused envelope and
        // cannot retire a newer stream that happens to reuse a voice ID.
        if let Some(audio) = audio {
            let streams: std::collections::BTreeSet<_> = self
                .live
                .values()
                .filter(|voice| voice.kind == StreamKind::Fire)
                .map(|voice| voice.stream)
                .collect();
            for stream in streams {
                if audio.retire_fire_stream(stream) {
                    self.live.retain(|_, voice| {
                        voice.kind != StreamKind::Fire || voice.stream != stream
                    });
                }
            }
        }
        for voice in self.live.values_mut() {
            if !voice.stopping {
                voice.stop = Some(0);
            }
        }
        if audio.is_none() {
            return self.live.is_empty();
        }
        let _ = self.refresh(audio, Vec3::ZERO, &[]);
        self.live.is_empty()
    }
    #[cfg(test)]
    pub fn submitted(&self) -> u64 {
        self.submitted
    }
    #[cfg(test)]
    pub fn live_count(&self) -> usize {
        self.live.len()
    }
    pub fn start(
        &mut self,
        key: Key,
        pcm: Option<&formats::bgw::Music>,
        position: Vec3,
        eye: Vec3,
        audio: Option<&Bgm>,
    ) -> bool {
        self.start_inner(
            key,
            pcm,
            Some(position),
            eye,
            audio,
            StreamKind::Ordinary,
            None,
        )
    }
    pub(crate) fn start_fire(
        &mut self,
        key: Key,
        pcm: Option<&formats::bgw::Music>,
        position: Vec3,
        eye: Vec3,
        audio: Option<&Bgm>,
        resource: (usize, u32),
    ) -> bool {
        self.start_inner(
            key,
            pcm,
            Some(position),
            eye,
            audio,
            StreamKind::Fire,
            Some(resource),
        )
    }
    #[allow(clippy::too_many_arguments)] // Restore staging carries every independent owner.
    pub(crate) fn start_owned(
        &mut self,
        fire: bool,
        key: Key,
        pcm: Option<&formats::bgw::Music>,
        position: Vec3,
        eye: Vec3,
        audio: Option<&Bgm>,
        resource: (usize, u32),
    ) -> bool {
        if fire {
            self.start_fire(key, pcm, position, eye, audio, resource)
        } else {
            self.start(key, pcm, position, eye, audio)
        }
    }
    /// The selected qstc60 has no spatial source; moving the camera cannot
    /// attenuate it or acquire an unrelated generator's stop ownership.
    pub fn start_nonspatial(
        &mut self,
        key: Key,
        pcm: Option<&formats::bgw::Music>,
        audio: Option<&Bgm>,
    ) -> bool {
        self.start_inner(
            key,
            pcm,
            None,
            Vec3::ZERO,
            audio,
            StreamKind::Ordinary,
            None,
        )
    }
    #[allow(clippy::too_many_arguments)] // Restore staging carries every independent owner.
    fn start_inner(
        &mut self,
        key: Key,
        pcm: Option<&formats::bgw::Music>,
        position: Option<Vec3>,
        eye: Vec3,
        audio: Option<&Bgm>,
        kind: StreamKind,
        resource: Option<(usize, u32)>,
    ) -> bool {
        if let Some(existing) = self.live.get(&key) {
            return existing.kind == kind;
        }
        let Some((pcm, audio)) = pcm.zip(audio) else {
            return false;
        };
        let volume = position.map_or(1., |p| gain(eye, p));
        let started = match kind {
            StreamKind::Ordinary => audio
                .play_voice(pcm, volume)
                .map(|handle| (audio.voice_epoch(), handle)),
            StreamKind::Fire => audio.play_fire_voice(pcm, volume),
        };
        let Some((stream, handle)) = started else {
            return false;
        };
        self.submitted += 1;
        self.live.insert(
            key,
            Voice {
                handle,
                stream,
                stop: None,
                stopping: false,
                position,
                kind,
                resource,
                level: None,
            },
        );
        true
    }
    pub fn stop(&mut self, key: Key, total: f32) {
        if let Some(voice) = self.live.get_mut(&key) {
            if voice.stopping {
                return;
            }
            voice.stop = Some(if total.is_finite() {
                total.max(0.).min(u32::MAX as f32) as u32
            } else {
                0
            });
        }
    }
    pub fn defer_finished(&mut self, finished: Vec<Key>) {
        self.finished.extend(finished);
    }
    /// The sound particle's current level (volume and range); applied at
    /// the next refresh. Not kept in Fire checkpoints (the action paths do
    /// not report levels).
    pub fn level(&mut self, key: Key, level: SoundLevel) {
        if let Some(voice) = self.live.get_mut(&key) {
            voice.level = Some(level);
        }
    }
    pub fn position(&mut self, key: Key, position: Vec3) {
        if let Some(voice) = self.live.get_mut(&key) {
            if voice.position.is_some() {
                voice.position = Some(position);
            }
        }
    }
    /// Return completed generator objects for Simulation's actual voice-finished callback.
    pub fn refresh(&mut self, audio: Option<&Bgm>, eye: Vec3, owners: &[(u64, usize)]) -> Vec<Key> {
        let mut finished = Vec::new();
        self.live.retain(|key, voice| {
            let Some(audio) = audio else {
                finished.push(*key);
                return false;
            };
            let epoch = match voice.kind {
                StreamKind::Ordinary => Some(audio.voice_epoch()),
                StreamKind::Fire => audio.fire_voice_epoch(),
            };
            if Some(voice.stream) != epoch {
                finished.push(*key);
                return false;
            }
            let active = match voice.kind {
                StreamKind::Ordinary => audio.voice_active(voice.handle),
                StreamKind::Fire => audio.fire_voice_active(voice.stream, voice.handle),
            };
            if !active {
                finished.push(*key);
                return false;
            }
            if !voice.stopping && voice.stop.is_none() && !owners.contains(&(key.0, key.1)) {
                voice.stop = Some(0);
            }
            if let Some(total) = voice.stop {
                let stopped = match voice.kind {
                    StreamKind::Ordinary => audio.stop_voice(voice.handle, total),
                    StreamKind::Fire => audio.stop_fire_voice(voice.stream, voice.handle, total),
                };
                if stopped {
                    voice.stop = None;
                    voice.stopping = true;
                }
            } else {
                let volume = voice
                    .position
                    .map_or(1., |p| level_gain(voice.level, eye, p));
                match voice.kind {
                    StreamKind::Ordinary => {
                        audio.voice_gain(voice.handle, volume);
                        if let Some(at) = voice.position {
                            audio.voice_side(voice.handle, eye, at);
                        }
                    }
                    StreamKind::Fire => {
                        audio.fire_voice_gain(voice.stream, voice.handle, volume);
                    }
                }
            }
            true
        });
        self.finished.extend(finished);
        std::mem::take(&mut self.finished)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fire_voice_owner_codec_rejects_truncated_and_oversized_extents() {
        assert!(CapturedFireVoices::decode(b"FVOW0001").is_err());
        let mut bytes = b"FVOW0001".to_vec();
        bytes.extend_from_slice(&u32::MAX.to_le_bytes());
        bytes.extend_from_slice(&1u32.to_le_bytes());
        assert!(CapturedFireVoices::decode(&bytes).is_err());
        bytes[8..12].copy_from_slice(&0u32.to_le_bytes());
        bytes[12..16].copy_from_slice(&257u32.to_le_bytes());
        assert!(CapturedFireVoices::decode(&bytes).is_err());
    }
    #[test]
    fn ordinary_action_voice_failed_start_and_invalid_stop_never_create_global_selector() {
        let mut voices = Voices::default();
        assert!(!voices.start((1, 0, 1), None, Vec3::ZERO, Vec3::ZERO, None));
        voices.stop((1, 0, 1), 30.);
        assert!(voices.live.is_empty());
        assert!(voices.refresh(None, Vec3::ZERO, &[]).is_empty());
        assert_eq!(gain(Vec3::ZERO, Vec3::ZERO), 1.);
        assert!(gain(Vec3::ZERO, Vec3::X * 100.) < 0.1);
    }
    #[test]
    fn sound_particle_level_scales_or_replaces_the_engine_attenuation() {
        use asset_cache::original_emote_particle::{SoundDistance, SoundRange};
        let at = Vec3::X * 10.;
        assert_eq!(level_gain(None, Vec3::ZERO, at), gain(Vec3::ZERO, at));
        // No range: the engine attenuation times the volume.
        let quiet = SoundLevel {
            volume: 0,
            range: None,
        };
        assert_eq!(level_gain(Some(quiet), Vec3::ZERO, at), 0.);
        // A range: the particle's own linear falloff.
        let ranged = SoundLevel {
            volume: 127,
            range: Some(SoundRange {
                near: 5.,
                far: 15.,
                distance: SoundDistance::Direct,
                keep: false,
            }),
        };
        assert_eq!(level_gain(Some(ranged), Vec3::ZERO, at), 63. / 127.);
        assert_eq!(level_gain(Some(ranged), Vec3::ZERO, at * 2.), 0.);
    }
    #[test]
    fn owned_voice_stream_replacement_cannot_stop_reused_numeric_voice_id() {
        if std::env::var_os("FFXI_TEST_AUDIO").is_none() {
            return;
        }
        let first = Bgm::from_optional_pcm(None).unwrap();
        let second = Bgm::from_optional_pcm(None).unwrap();
        first.active(true);
        second.active(true);
        assert_ne!(first.voice_epoch(), second.voice_epoch());
        let pcm = formats::bgw::Music {
            rate: 48000,
            channels: 1,
            loop_start: Some(0),
            samples: vec![100; 4800],
        };
        let mut voices = Voices::default();
        assert!(voices.start_nonspatial((1, 1, 1), Some(&pcm), Some(&first)));
        let old = voices.live[&(1, 1, 1)].handle;
        let replacement = second.play_voice(&pcm, 1.).unwrap();
        assert_eq!(
            old, replacement,
            "numeric IDs intentionally restart in a new backend"
        );
        voices.stop((1, 1, 1), 0.);
        assert_eq!(
            voices.refresh(Some(&second), Vec3::ZERO, &[]),
            vec![(1, 1, 1)]
        );
        assert!(second.voice_active(replacement));
        assert!(voices.live.is_empty());
    }
}
