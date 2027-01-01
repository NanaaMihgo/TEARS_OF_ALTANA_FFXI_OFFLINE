//! Native PCM playback (ALSA on Linux, WASAPI on Windows); the renderer
//! never waits for the audio device.
use crate::cues::Cue;
use crate::voices::{Command as VoiceCommand, Pool as VoicePool, VoiceId};
pub mod checkpoint;
use checkpoint::OwnedCommand;
use formats::bgw::Music;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::mpsc::{self, Receiver, SyncSender};
use std::sync::{
    atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering},
    Arc, Mutex,
};
use std::thread::{self, JoinHandle};
use std::time::Duration;

#[derive(Default)]
struct OwnedCommands {
    next: u32,
    pending: VecDeque<OwnedCommand>,
    live: BTreeSet<VoiceId>,
    staging: bool,
    pcm_samples: BTreeMap<VoiceId, usize>,
}
impl OwnedCommands {
    /// Queue a gain change, folding it into this voice's pending Start or
    /// Gain when no capture or stage request lies between them. A gain is a
    /// plain assignment that commutes with Stop and is overwritten by a later
    /// gain, so the worker's next batch yields the same voice state. Without
    /// the fold a caller refreshing gains faster than the worker drains
    /// (fast checks) fills the bounded queue and refuses later voice starts
    /// depending on thread timing.
    fn queue_gain(&mut self, id: VoiceId, gain: f32) -> bool {
        if self.staging {
            return false;
        }
        for command in self.pending.iter_mut().rev() {
            match command {
                OwnedCommand::Voice(VoiceCommand::Gain(other, value))
                | OwnedCommand::Voice(VoiceCommand::Start(other, _, _, value))
                    if *other == id =>
                {
                    *value = gain;
                    return true;
                }
                OwnedCommand::Voice(_) => {}
                _ => break,
            }
        }
        if self.pending.len() >= 128 {
            return false;
        }
        self.pending
            .push_back(OwnedCommand::Voice(VoiceCommand::Gain(id, gain)));
        true
    }
    /// Queue a voice's side, folding it into its pending one as
    /// [`Self::queue_gain`] does.
    fn queue_pan(&mut self, id: VoiceId, pan: f32) -> bool {
        if self.staging {
            return false;
        }
        for command in self.pending.iter_mut().rev() {
            match command {
                OwnedCommand::Voice(VoiceCommand::Pan(other, value)) if *other == id => {
                    *value = pan;
                    return true;
                }
                OwnedCommand::Voice(_) => {}
                _ => break,
            }
        }
        if self.pending.len() >= 128 {
            return false;
        }
        self.pending
            .push_back(OwnedCommand::Voice(VoiceCommand::Pan(id, pan)));
        true
    }
}
struct Controls {
    identity: u64,
    checkpointable: bool,
    capture_busy: AtomicBool,
    restore_committed: AtomicBool,
    owned: Mutex<OwnedCommands>,
    stop: AtomicBool,
    active: AtomicBool,
    volume: AtomicU32,
    /// The music's own gain (percent) under the stream volume: an event's
    /// BGM volume change scales the music, not the one-shots.
    music_volume: AtomicU32,
    /// The player's effects gain (percent, default 100) for authored cues
    /// and caller PCM one-shots, under the stream volume.
    effects_volume: AtomicU32,
    /// The player's voice gain (percent, default 100) for the owned voice
    /// pool (action, ambience and spell voices), under the stream volume.
    voice_volume: AtomicU32,
    frames: AtomicU64,
    failed: AtomicBool,
    cues: SyncSender<(u64, Shot)>,
    cue_epoch: AtomicU64,
    /// Stage S4b: a pending music change for the worker.
    swap: Mutex<Option<Swap>>,
    /// Stage S4b: the music cursor (frames) the worker last wrote from.
    position: AtomicU64,
}

/// Stage S4b: replace the playing music (or silence it) from a frame.
/// `once` stops a track without loop metadata at its end instead of
/// repeating it.
struct Swap {
    music: Option<Arc<Music>>,
    frame: usize,
    once: bool,
}

/// One queued one-shot: an authored tone, or caller PCM (mono, already at
/// the stream rate, gain applied).
enum Shot {
    Cue(Cue),
    Pcm(Vec<i16>),
}

/// Optional caller-selected BGM plus bounded authored one-shots in one device stream.
/// Decoded music loop points are used; tracks without a loop repeat from the start.
pub struct Playback {
    identity: u64,
    controls: Arc<Controls>,
    worker: Option<JoinHandle<()>>,
    rate: u32,
    /// Event-clock streams mix here, on the caller's thread, instead of on a
    /// device worker.
    clocked: Option<Mutex<Clocked>>,
}

impl Playback {
    pub fn start(music: Music, device: String) -> Result<Self, String> {
        music.validate().map_err(|e| e.to_string())?;
        Self::start_mix(Some(music), device)
    }
    pub fn effects(device: String) -> Result<Self, String> {
        Self::start_mix(None, device)
    }
    /// Separate 48kHz owned-voice stream with bounded original mix history.
    /// It starts inactive; ordinary music/cue streams keep their existing path.
    pub fn checkpointed_effects(device: String) -> Result<Self, String> {
        Self::start_mix_kind(None, Some(device), true)
    }
    /// An effects stream on the caller's event clock: it opens no device and
    /// mixes only when [`Self::advance_clock`] advances simulated time, so a
    /// check that runs event frames faster than real time sees voices end,
    /// stop and count against the voice limit at the same event frames on
    /// every run. Interactive play keeps the device-paced streams.
    pub fn effects_on_event_clock() -> Result<Self, String> {
        Self::start_mix_kind(None, None, false)
    }
    /// [`Self::checkpointed_effects`] on the caller's event clock.
    pub fn checkpointed_effects_on_event_clock() -> Result<Self, String> {
        Self::start_mix_kind(None, None, true)
    }
    /// Advance an event-clock stream by `frames` of simulated time at
    /// [`Self::rate`], mixing every whole 512-frame period now. A device-paced
    /// stream ignores it and reports false.
    pub fn advance_clock(&self, frames: u64) -> bool {
        let Some(clocked) = &self.clocked else {
            return false;
        };
        let result = clocked
            .lock()
            .map_err(|_| "audio event clock poisoned".to_string())
            .and_then(|mut c| c.advance(&self.controls, frames));
        if let Err(error) = result {
            if !self.controls.failed.swap(true, Ordering::Relaxed) {
                log::warn!("Audio disabled: {error}");
            }
            return false;
        }
        true
    }
    /// Whether this stream follows the caller's event clock.
    pub fn on_event_clock(&self) -> bool {
        self.clocked.is_some()
    }
    /// Stage S4b: a 48 kHz stereo stream whose music the caller switches
    /// with [`Self::set_music`]; it starts silent.
    pub fn switching(device: String) -> Result<Self, String> {
        Self::start_mix(None, device)
    }
    /// Stage S4b: play `music` (already at [`Self::rate`] and
    /// [`SWITCH_CHANNELS`]; see [`fit`]) from `frame`, or silence the music
    /// with `None`. Takes effect at the worker's next period.
    pub fn set_music(&self, music: Option<Arc<Music>>, frame: usize, once: bool) -> bool {
        if self.controls.checkpointable {
            return false;
        }
        if music.as_ref().is_some_and(|m| {
            m.rate != self.rate || m.channels != SWITCH_CHANNELS || m.validate().is_err()
        }) {
            return false;
        }
        let frame = music
            .as_ref()
            .map_or(0, |m| frame.min(m.samples.len() / m.channels as usize - 1));
        if let Ok(mut swap) = self.controls.swap.lock() {
            *swap = Some(Swap { music, frame, once });
            self.controls
                .position
                .store(frame as u64, Ordering::Relaxed);
            return true;
        }
        false
    }
    /// Stage S4b: the music frame playing now (the cursor after the last
    /// write, or the frame a pending change starts from).
    pub fn music_position(&self) -> usize {
        self.controls.position.load(Ordering::Relaxed) as usize
    }
    fn start_mix(music: Option<Music>, device: String) -> Result<Self, String> {
        Self::start_mix_kind(music, Some(device), false)
    }
    /// `device: None` runs the stream on the caller's event clock.
    fn start_mix_kind(
        music: Option<Music>,
        device: Option<String>,
        checkpointable: bool,
    ) -> Result<Self, String> {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let mut identity = NEXT.load(Ordering::Relaxed);
        loop {
            let next = identity
                .checked_add(1)
                .ok_or("Audio stream identity exhausted")?;
            match NEXT.compare_exchange_weak(identity, next, Ordering::Relaxed, Ordering::Relaxed) {
                Ok(_) => break,
                Err(actual) => identity = actual,
            }
        }
        let rate = music.as_ref().map_or(48000, |m| m.rate);
        let music = music.map(Arc::new);
        let (cues, pending) = mpsc::sync_channel(8);
        let controls = Arc::new(Controls {
            identity,
            checkpointable,
            capture_busy: AtomicBool::new(false),
            restore_committed: AtomicBool::new(false),
            owned: Mutex::new(OwnedCommands::default()),
            stop: AtomicBool::new(false),
            active: AtomicBool::new(false),
            volume: AtomicU32::new(35),
            music_volume: AtomicU32::new(100),
            effects_volume: AtomicU32::new(100),
            voice_volume: AtomicU32::new(100),
            frames: AtomicU64::new(0),
            failed: AtomicBool::new(false),
            cues,
            cue_epoch: AtomicU64::new(0),
            swap: Mutex::new(None),
            position: AtomicU64::new(0),
        });
        let Some(device) = device else {
            return Ok(Self {
                identity,
                controls,
                worker: None,
                rate,
                clocked: Some(Mutex::new(Clocked {
                    worker: Worker::new(music),
                    pending,
                    credit: 0,
                    total: 0,
                })),
            });
        };
        let state = controls.clone();
        let worker = thread::Builder::new()
            .name("audio-playback".into())
            .spawn(move || {
                if let Err(error) = run(music, &device, &state, pending) {
                    state.failed.store(true, Ordering::Relaxed);
                    log::warn!("Audio disabled: {error}");
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(Self {
            identity,
            controls,
            worker: Some(worker),
            rate,
            clocked: None,
        })
    }
    /// The stream's sample rate; one-shot PCM must already use it.
    pub fn rate(&self) -> u32 {
        self.rate
    }
    /// Process-local stream life. Voice IDs are scoped to this allocation.
    pub fn identity(&self) -> u64 {
        self.identity
    }
    /// Bounded, nonblocking one-shot enqueue; inactive cues are discarded.
    pub fn cue(&self, cue: Cue) -> bool {
        self.shot(Shot::Cue(cue))
    }
    /// Bounded, nonblocking one-shot of caller PCM: mono samples at
    /// [`Self::rate`], played on every channel. Inactive shots are discarded.
    pub fn pcm(&self, samples: Vec<i16>) -> bool {
        !samples.is_empty() && samples.len() <= 64 * 1024 * 1024 && self.shot(Shot::Pcm(samples))
    }
    fn shot(&self, shot: Shot) -> bool {
        !self.controls.checkpointable
            && self.controls.active.load(Ordering::Relaxed)
            && !self.failed()
            && self
                .controls
                .cues
                .try_send((self.controls.cue_epoch.load(Ordering::Relaxed), shot))
                .is_ok()
    }
    /// Queue owned mono PCM and reserve a distinct positive31-bit handle.
    /// Pending requests count as live, avoiding races with the worker census.
    pub fn voice(&self, samples: Vec<i16>, gain: f32) -> Option<VoiceId> {
        self.voice_with_loop(samples, None, gain)
    }
    /// Owned PCM source loop, in mono frames at this stream's rate. The intro
    /// plays once; an active loop ends only through its own stop or teardown.
    pub fn voice_with_loop(
        &self,
        samples: Vec<i16>,
        loop_start: Option<usize>,
        gain: f32,
    ) -> Option<VoiceId> {
        if samples.is_empty()
            || samples.len() > 64 * 1024 * 1024
            || loop_start.is_some_and(|start| start >= samples.len())
            || !gain.is_finite()
            || gain < 0.
            || self.failed()
            || !self.controls.active.load(Ordering::Relaxed)
        {
            return None;
        }
        let mut state = self.controls.owned.lock().ok()?;
        if state.staging || state.pending.len() >= 128 || state.live.len() >= 64 {
            return None;
        }
        if self.controls.checkpointable
            && state
                .pcm_samples
                .values()
                .try_fold(samples.len(), |sum, n| sum.checked_add(*n))
                .is_none_or(|total| total > crate::voices::checkpoint::MAX_PCM_SAMPLES)
        {
            return None;
        }
        loop {
            state.next = (state.next.wrapping_add(1) & 0x7fffffff).max(1);
            let id = VoiceId(state.next);
            if state.live.insert(id) {
                if self.controls.checkpointable {
                    state.pcm_samples.insert(id, samples.len());
                }
                state
                    .pending
                    .push_back(OwnedCommand::Voice(VoiceCommand::Start(
                        id,
                        samples,
                        loop_start,
                        gain.min(1.),
                    )));
                return Some(id);
            }
        }
    }
    pub fn stop_voice(&self, id: VoiceId, duration: u32) -> bool {
        let Ok(mut state) = self.controls.owned.lock() else {
            return false;
        };
        if !state.live.contains(&id) {
            return true;
        }
        if state.staging || state.pending.len() >= 128 {
            return false;
        }
        state
            .pending
            .push_back(OwnedCommand::Voice(VoiceCommand::Stop(id, duration)));
        true
    }
    pub fn voice_gain(&self, id: VoiceId, gain: f32) -> bool {
        if !gain.is_finite() || gain < 0. {
            return false;
        }
        let Ok(mut state) = self.controls.owned.lock() else {
            return false;
        };
        if !state.live.contains(&id) {
            return true;
        }
        state.queue_gain(id, gain.min(1.))
    }
    /// Move a voice between the sides: -1 left, 0 the middle, 1 right.
    pub fn voice_pan(&self, id: VoiceId, pan: f32) -> bool {
        if !pan.is_finite() {
            return false;
        }
        let Ok(mut state) = self.controls.owned.lock() else {
            return false;
        };
        if !state.live.contains(&id) {
            return true;
        }
        state.queue_pan(id, pan.clamp(-1., 1.))
    }
    pub fn voice_active(&self, id: VoiceId) -> bool {
        !self.failed()
            && self
                .controls
                .owned
                .lock()
                .is_ok_and(|s| s.live.contains(&id))
    }
    /// Cancel pending/playing one-shots without changing the music cursor.
    pub fn cancel_cues(&self) {
        self.controls.cue_epoch.fetch_add(1, Ordering::Relaxed);
    }
    pub fn set_active(&self, active: bool) {
        self.controls.active.store(active, Ordering::Relaxed);
    }
    pub fn set_volume(&self, percent: u32) {
        self.controls
            .volume
            .store(percent.min(100), Ordering::Relaxed);
    }
    /// The music's own gain (percent, default 100) under the stream volume;
    /// one-shots and voices keep the stream volume.
    pub fn set_music_volume(&self, percent: u32) {
        self.controls
            .music_volume
            .store(percent.min(100), Ordering::Relaxed);
    }
    pub fn music_volume(&self) -> u32 {
        self.controls.music_volume.load(Ordering::Relaxed)
    }
    /// The one-shots' own gain (percent, default 100) under the stream
    /// volume: authored cues and caller PCM.
    pub fn set_effects_volume(&self, percent: u32) {
        self.controls
            .effects_volume
            .store(percent.min(100), Ordering::Relaxed);
    }
    pub fn effects_volume(&self) -> u32 {
        self.controls.effects_volume.load(Ordering::Relaxed)
    }
    /// The owned voice pool's own gain (percent, default 100) under the
    /// stream volume.
    pub fn set_voice_volume(&self, percent: u32) {
        self.controls
            .voice_volume
            .store(percent.min(100), Ordering::Relaxed);
    }
    pub fn voice_volume(&self) -> u32 {
        self.controls.voice_volume.load(Ordering::Relaxed)
    }
    pub fn frames_written(&self) -> u64 {
        self.controls.frames.load(Ordering::Relaxed)
    }
    pub fn failed(&self) -> bool {
        self.controls.failed.load(Ordering::Relaxed)
    }
}
impl Drop for Playback {
    fn drop(&mut self) {
        self.controls.stop.store(true, Ordering::Relaxed);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

/// Stage S4b: the channel count of a [`Playback::switching`] stream.
pub const SWITCH_CHANNELS: u16 = 2;

/// Stage S4b: `music` linearly resampled to `rate` and mapped to
/// `channels` (mono duplicated, stereo averaged to mono); its loop start
/// scales with the rate.
pub fn fit(music: &Music, rate: u32, channels: u16) -> Music {
    let from = music.channels as usize;
    let frames = music.samples.len() / from.max(1);
    let to = channels as usize;
    if music.rate == rate && from == to {
        return music.clone();
    }
    let step = f64::from(music.rate) / f64::from(rate);
    let count = ((frames as f64) / step).floor().max(1.) as usize;
    let sample = |frame: usize, channel: usize| -> f64 {
        let frame = frame.min(frames.saturating_sub(1));
        if from == to {
            f64::from(music.samples[frame * from + channel])
        } else if from == 1 {
            f64::from(music.samples[frame])
        } else {
            (0..from)
                .map(|c| f64::from(music.samples[frame * from + c]))
                .sum::<f64>()
                / from as f64
        }
    };
    let mut samples = Vec::with_capacity(count * to);
    for i in 0..count {
        let at = i as f64 * step;
        let j = at as usize;
        for c in 0..to {
            let (a, b) = (sample(j, c), sample(j + 1, c));
            samples.push((a + (b - a) * at.fract()).round().clamp(-32768., 32767.) as i16);
        }
    }
    Music {
        rate,
        channels,
        loop_start: music
            .loop_start
            .map(|l| (((l as f64) / step) as usize).min(count - 1)),
        samples,
    }
}

struct Cursor {
    frame: usize,
}
struct Voice {
    samples: Vec<i16>,
    frame: usize,
}
struct Mixer {
    cursor: Cursor,
    voices: Vec<Voice>,
    epoch: u64,
    owned: VoicePool,
}
impl Mixer {
    fn new() -> Self {
        Self {
            cursor: Cursor { frame: 0 },
            voices: Vec::new(),
            epoch: 0,
            owned: VoicePool::default(),
        }
    }
    fn receive(&mut self, pending: &Receiver<(u64, Shot)>, epoch: u64, rate: u32, active: bool) {
        if self.epoch != epoch {
            self.voices.clear();
            self.epoch = epoch;
        }
        for _ in 0..8 {
            let Ok((generation, shot)) = pending.try_recv() else {
                break;
            };
            if active && generation == epoch {
                match shot {
                    Shot::Cue(cue) => self.cue(cue, rate),
                    Shot::Pcm(samples) => self.pcm(samples),
                }
            }
        }
        if !active {
            self.voices.clear();
        }
    }
    fn cue(&mut self, cue: Cue, rate: u32) {
        self.pcm(crate::cues::synth(cue, rate));
    }
    fn pcm(&mut self, samples: Vec<i16>) {
        if self.voices.len() < 8 {
            self.voices.push(Voice { samples, frame: 0 });
        }
    }
    #[cfg(test)]
    fn render(
        &self,
        music: Option<&Music>,
        volume: u32,
        channels: usize,
        frames: usize,
    ) -> Vec<i16> {
        self.render_scaled(music, 100, volume, channels, frames)
    }
    /// `render` with the music alone scaled by `music_volume` percent.
    #[cfg(test)]
    fn render_scaled(
        &self,
        music: Option<&Music>,
        music_volume: u32,
        volume: u32,
        channels: usize,
        frames: usize,
    ) -> Vec<i16> {
        self.render_mixed(music, [music_volume, 100, 100], volume, channels, frames)
    }
    /// `render` with the music, the one-shots and the owned voices scaled by
    /// their own percent `gains` under the stream `volume`. At 100 each
    /// part is exactly its unscaled sum.
    fn render_mixed(
        &self,
        music: Option<&Music>,
        gains: [u32; 3],
        volume: u32,
        channels: usize,
        frames: usize,
    ) -> Vec<i16> {
        let [music_volume, effects, voices] = gains.map(|g| i64::from(g.min(100)));
        let base = music
            .map(|m| self.cursor.render(m, music_volume as u32, frames))
            .unwrap_or_else(|| vec![0; frames * channels]);
        base.into_iter()
            .enumerate()
            .map(|(i, sample)| {
                let mut shots = 0i32;
                for voice in &self.voices {
                    shots += voice
                        .samples
                        .get(voice.frame + i / channels)
                        .copied()
                        .unwrap_or(0) as i32;
                }
                let mixed = i64::from(sample)
                    + i64::from(shots) * effects / 100
                    + self
                        .owned
                        .sample_on(i / channels, (channels == 2).then_some(i % 2 == 1))
                        * voices
                        / 100;
                (mixed * i64::from(volume.min(100)) / 100)
                    .clamp(i64::from(i16::MIN), i64::from(i16::MAX)) as i16
            })
            .collect()
    }
    /// Advances the music and voices; whether a track without loop
    /// metadata passed its end.
    fn advance(&mut self, music: Option<&Music>, frames: usize) -> bool {
        let ended = music.is_some_and(|music| {
            let total = music.samples.len() / music.channels as usize;
            let ended = music.loop_start.is_none() && self.cursor.frame + frames >= total;
            self.cursor.advance(music, frames);
            ended
        });
        for voice in &mut self.voices {
            voice.frame += frames;
        }
        self.voices.retain(|v| v.frame < v.samples.len());
        self.owned.advance(frames);
        ended
    }
}
impl Cursor {
    fn frame_after(&self, music: &Music, offset: usize) -> usize {
        let total = music.samples.len() / music.channels as usize;
        let frame = self.frame + offset;
        if frame < total {
            frame
        } else {
            let start = music.loop_start.unwrap_or(0);
            start + (frame - total) % (total - start)
        }
    }
    fn render(&self, music: &Music, volume: u32, frames: usize) -> Vec<i16> {
        let channels = music.channels as usize;
        (0..frames * channels)
            .map(|i| {
                let source = self.frame_after(music, i / channels) * channels + i % channels;
                (music.samples[source] as i32 * volume.min(100) as i32 / 100) as i16
            })
            .collect()
    }
    fn advance(&mut self, music: &Music, frames: usize) {
        self.frame = self.frame_after(music, frames);
    }
}

fn update_device_active(
    sink: &mut impl checkpoint::DeviceQueue,
    checkpointable: bool,
    was_active: bool,
    active: bool,
    capture_frozen: bool,
) -> Result<(), String> {
    if checkpointable {
        if !active {
            sink.pause(true)?;
        } else if !capture_frozen {
            sink.pause(false)?;
        }
    } else if was_active && !active {
        sink.clear()?;
    }
    Ok(())
}
/// A PCM destination for one mix period: the native device, or the
/// event clock's virtual queue.
trait Device: checkpoint::DeviceQueue {
    fn write(&mut self, pcm: &[i16], channels: usize) -> Result<usize, String>;
}
/// The event clock's device: it accepts every frame at once and holds none,
/// so a voice's life is exactly its mixed frames.
struct EventDevice;
impl checkpoint::DeviceQueue for EventDevice {
    fn clear(&mut self) -> Result<(), String> {
        Ok(())
    }
    fn delay(&self) -> Result<usize, String> {
        Ok(0)
    }
    fn pause(&mut self, _paused: bool) -> Result<(), String> {
        Ok(())
    }
    fn capacity(&self) -> usize {
        crate::voices::checkpoint::MAX_QUEUED_FRAMES
    }
}
impl Device for EventDevice {
    fn write(&mut self, pcm: &[i16], channels: usize) -> Result<usize, String> {
        Ok(pcm.len() / channels)
    }
}
/// The outcome of one mix period.
enum Period {
    /// Inactive, frozen or staging: nothing mixed.
    Idle,
    /// `written` frames were accepted; `priming` replayed a restore.
    Wrote { written: usize, priming: bool },
}
/// The mixer state one stream's periods run on, whichever clock paces them.
struct Worker {
    music: Option<Arc<Music>>,
    rate: u32,
    channels: u16,
    once: bool,
    mixer: Mixer,
    checkpoints: checkpoint::Service,
    active: bool,
    envelope_elapsed: Duration,
    transition_error: Option<String>,
}
impl Worker {
    fn new(music: Option<Arc<Music>>) -> Self {
        Self {
            rate: music.as_ref().map_or(48000, |m| m.rate),
            channels: music.as_ref().map_or(SWITCH_CHANNELS, |m| m.channels),
            music,
            once: false,
            mixer: Mixer::new(),
            checkpoints: checkpoint::Service::default(),
            active: false,
            envelope_elapsed: Duration::ZERO,
            transition_error: None,
        }
    }
    /// One mix period of up to 512 frames. `elapsed` is the stream time
    /// since the previous period; it advances the 16 ms stop envelopes only
    /// while the stream ran.
    fn period(
        &mut self,
        controls: &Controls,
        pending: &Receiver<(u64, Shot)>,
        sink: &mut impl Device,
        elapsed: impl FnOnce() -> Duration,
    ) -> Result<Period, String> {
        let was_active = self.active;
        let next = controls.active.load(Ordering::Relaxed);
        let queue_transition = update_device_active(
            sink,
            controls.checkpointable,
            was_active,
            next,
            self.checkpoints.frozen(),
        );
        if let Err(error) = &queue_transition {
            if !controls.checkpointable {
                return Err(error.clone());
            }
            if self.transition_error.as_ref() != Some(error) {
                log::warn!("Owned audio pause/resume unavailable; queue retained: {error}");
            }
            self.transition_error = Some(error.clone());
        } else {
            self.transition_error = None;
        }
        self.active = next;
        let elapsed = elapsed();
        if was_active && self.active && queue_transition.is_ok() && self.checkpoints.ready_to_run()
        {
            self.envelope_elapsed += elapsed;
        }
        // Existing envelopes update BEFORE consuming newly queued stop commands.
        while self.envelope_elapsed >= Duration::from_millis(16) {
            self.mixer.owned.tick();
            self.envelope_elapsed -= Duration::from_millis(16);
        }
        self.checkpoints.received(
            controls,
            &mut self.mixer.owned,
            sink,
            &mut self.envelope_elapsed,
            self.rate,
        )?;
        let epoch = controls.cue_epoch.load(Ordering::Relaxed);
        self.mixer.receive(pending, epoch, self.rate, self.active);
        if let Some(swap) = controls.swap.lock().ok().and_then(|mut s| s.take()) {
            self.mixer.cursor.frame = swap.frame;
            self.music = swap
                .music
                .filter(|m| m.channels == self.channels && m.rate == self.rate);
            self.once = swap.once;
        }
        if !self.active || queue_transition.is_err() || !self.checkpoints.ready_to_run() {
            self.mixer.voices.clear();
            return Ok(Period::Idle);
        }
        let channels = self.channels as usize;
        let master = controls.volume.load(Ordering::Relaxed).min(100) as u8;
        let priming = self.checkpoints.priming();
        let (pcm, contributions, master) = match self.checkpoints.prime_pcm(channels, master == 0) {
            Some(prime) => prime,
            None => {
                let contributions = if controls.checkpointable {
                    self.mixer.owned.contributions(512)
                } else {
                    Default::default()
                };
                (
                    self.mixer.render_mixed(
                        self.music.as_deref(),
                        [
                            controls.music_volume.load(Ordering::Relaxed),
                            controls.effects_volume.load(Ordering::Relaxed),
                            controls.voice_volume.load(Ordering::Relaxed),
                        ],
                        u32::from(master),
                        channels,
                        512,
                    ),
                    contributions,
                    master,
                )
            }
        };
        let written = sink.write(&pcm, channels)?;
        if controls.checkpointable {
            self.checkpoints
                .written(written, master, contributions, priming)?;
        }
        if !priming && self.mixer.advance(self.music.as_deref(), written) && self.once {
            self.music = None;
        }
        controls
            .position
            .store(self.mixer.cursor.frame as u64, Ordering::Relaxed);
        controls.frames.fetch_add(written as u64, Ordering::Relaxed);
        Ok(Period::Wrote { written, priming })
    }
}
/// A stream paced by the caller's event clock instead of the device: each
/// [`Playback::advance_clock`] mixes whole 512-frame periods of simulated
/// time synchronously, so voice life, the census and the voice limit follow
/// event frames whatever the wall clock does.
struct Clocked {
    worker: Worker,
    pending: Receiver<(u64, Shot)>,
    /// Frames advanced but not yet mixed (less than one period).
    credit: u64,
    /// Frames mixed since the stream started.
    total: u64,
}
impl Clocked {
    fn advance(&mut self, controls: &Controls, frames: u64) -> Result<(), String> {
        self.credit = self.credit.saturating_add(frames);
        let rate = u128::from(self.worker.rate);
        let nanos = |frames: u64| u128::from(frames) * 1_000_000_000 / rate;
        while self.credit >= 512 {
            let step = (nanos(self.total + 512) - nanos(self.total)) as u64;
            self.total += 512;
            self.credit -= 512;
            self.worker
                .period(controls, &self.pending, &mut EventDevice, || {
                    Duration::from_nanos(step)
                })?;
        }
        Ok(())
    }
}
#[cfg(target_os = "linux")]
impl Device for linux::Sink {
    fn write(&mut self, pcm: &[i16], channels: usize) -> Result<usize, String> {
        linux::Sink::write(self, pcm, channels)
    }
}
/// Opens the stream's native device and runs its periods until stopped.
/// Linux plays through ALSA (whose own `null` PCM serves the checks).
#[cfg(target_os = "linux")]
fn run(
    music: Option<Arc<Music>>,
    device: &str,
    controls: &Controls,
    pending: Receiver<(u64, Shot)>,
) -> Result<(), String> {
    let worker = Worker::new(music);
    if device.starts_with(null::FILE) {
        if let Some(sink) = null::Sink::named(device, worker.channels, worker.rate) {
            return paced(worker, sink?, "recording", device, controls, pending);
        }
    }
    let sink = linux::Sink::open(device, worker.channels, worker.rate)?;
    paced(worker, sink, "ALSA", device, controls, pending)
}
/// Windows plays through WASAPI; `null` is the software [`null::Sink`], the
/// stand-in for ALSA's `null` PCM that the checks select.
#[cfg(windows)]
fn run(
    music: Option<Arc<Music>>,
    device: &str,
    controls: &Controls,
    pending: Receiver<(u64, Shot)>,
) -> Result<(), String> {
    let worker = Worker::new(music);
    if let Some(sink) = null::Sink::named(device, worker.channels, worker.rate) {
        return paced(worker, sink?, "software", device, controls, pending);
    }
    let sink = wasapi::Sink::open(device, worker.channels, worker.rate)?;
    paced(worker, sink, "WASAPI", device, controls, pending)
}
/// Other systems have no native backend yet; only `null` plays.
#[cfg(not(any(target_os = "linux", windows)))]
fn run(
    music: Option<Arc<Music>>,
    device: &str,
    controls: &Controls,
    pending: Receiver<(u64, Shot)>,
) -> Result<(), String> {
    let worker = Worker::new(music);
    let sink = null::Sink::named(device, worker.channels, worker.rate)
        .ok_or("native audio backend requires Linux or Windows")??;
    paced(worker, sink, "software", device, controls, pending)
}
/// Runs device-paced mix periods into `sink` until the stream stops.
fn paced(
    mut worker: Worker,
    mut sink: impl Device,
    backend: &str,
    device: &str,
    controls: &Controls,
    pending: Receiver<(u64, Shot)>,
) -> Result<(), String> {
    let (rate, channels) = (worker.rate, worker.channels);
    log::info!(
        "Audio PCM ready: {rate} Hz, {channels} channels, BGM={}; {backend} device {device}",
        worker.music.is_some()
    );
    let period = Duration::from_secs_f64(512.0 / rate as f64);
    let mut deadline = std::time::Instant::now();
    let mut envelope_clock = deadline;
    while !controls.stop.load(Ordering::Relaxed) {
        let outcome = worker.period(controls, &pending, &mut sink, || {
            let clock = std::time::Instant::now();
            let elapsed = clock.saturating_duration_since(envelope_clock);
            envelope_clock = clock;
            elapsed
        })?;
        let Period::Wrote { written, priming } = outcome else {
            deadline = std::time::Instant::now();
            thread::sleep(Duration::from_millis(10));
            continue;
        };
        // Pace against an absolute deadline so OS sleep overhead does not
        // accumulate into slow playback. Bound catch-up after long scheduling stalls.
        if priming {
            deadline = std::time::Instant::now();
        } else {
            deadline += Duration::from_secs_f64(written as f64 / rate as f64);
        }
        let now = std::time::Instant::now();
        if now.saturating_duration_since(deadline) > period * 4 {
            deadline = now;
        }
        let delay = if written == 0 {
            Duration::from_millis(2)
        } else {
            deadline.saturating_duration_since(now)
        };
        thread::sleep(delay);
    }
    Ok(())
}
// Linux plays `null` through ALSA's own, and only recordings through this.
mod null;
#[cfg(windows)]
mod wasapi;

#[cfg(target_os = "linux")]
mod linux {
    use libloading::Library;
    use std::ffi::{c_int, c_long, c_uint, c_ulong, c_void, CStr, CString};
    type Simple = unsafe extern "C" fn(*mut c_void) -> c_int;
    const PREPARED: c_int = 2;
    const RUNNING: c_int = 3;
    const XRUN: c_int = 4;
    const PAUSED: c_int = 6;
    const SUSPENDED: c_int = 7;
    /// ALSA state, not an accepted-write flag, determines whether pause is
    /// legal. PREPARED may already contain accepted but unplayed frames.
    fn pause_command(state: c_int, paused: bool) -> Result<Option<bool>, String> {
        match state {
            PREPARED => Ok(None),
            RUNNING => Ok(paused.then_some(true)),
            PAUSED => Ok((!paused).then_some(false)),
            // Resume the existing write-side underrun/suspend recovery. An
            // exact capture in either state must still refuse, never clear.
            XRUN | SUSPENDED if !paused => Ok(None),
            _ => Err(format!(
                "audio PCM state {state} cannot preserve a paused queue"
            )),
        }
    }
    pub(super) struct Sink {
        pub(super) buffer_frames: usize,
        pcm: *mut c_void,
        close: Simple,
        drop_pcm: Simple,
        prepare: Simple,
        write: unsafe extern "C" fn(*mut c_void, *const c_void, c_ulong) -> c_long,
        delay: unsafe extern "C" fn(*mut c_void, *mut c_long) -> c_int,
        pause_pcm: unsafe extern "C" fn(*mut c_void, c_int) -> c_int,
        state: Simple,
        error: unsafe extern "C" fn(c_int) -> *const std::ffi::c_char,
        // Keep the library loaded until after closing PCM and all function use.
        _library: Library,
    }
    impl Sink {
        pub(super) fn open(device: &str, channels: u16, rate: u32) -> Result<Self, String> {
            let name = CString::new(device).map_err(|_| "audio device contains NUL")?;
            // SAFETY: signatures/enums follow installed ALSA pcm.h. Opaque PCM
            // is created, accessed and closed solely by this worker thread.
            unsafe {
                let library = Library::new("libasound.so.2").map_err(|e| e.to_string())?;
                let open = *library
                    .get::<unsafe extern "C" fn(
                        *mut *mut c_void,
                        *const std::ffi::c_char,
                        c_int,
                        c_int,
                    ) -> c_int>(b"snd_pcm_open\0")
                    .map_err(|e| e.to_string())?;
                let set = *library
                    .get::<unsafe extern "C" fn(
                        *mut c_void,
                        c_int,
                        c_int,
                        c_uint,
                        c_uint,
                        c_int,
                        c_uint,
                    ) -> c_int>(b"snd_pcm_set_params\0")
                    .map_err(|e| e.to_string())?;
                let close = *library
                    .get::<Simple>(b"snd_pcm_close\0")
                    .map_err(|e| e.to_string())?;
                let drop_pcm = *library
                    .get::<Simple>(b"snd_pcm_drop\0")
                    .map_err(|e| e.to_string())?;
                let prepare = *library
                    .get::<Simple>(b"snd_pcm_prepare\0")
                    .map_err(|e| e.to_string())?;
                let write = *library
                    .get::<unsafe extern "C" fn(*mut c_void, *const c_void, c_ulong) -> c_long>(
                        b"snd_pcm_writei\0",
                    )
                    .map_err(|e| e.to_string())?;
                let error = *library
                    .get::<unsafe extern "C" fn(c_int) -> *const std::ffi::c_char>(
                        b"snd_strerror\0",
                    )
                    .map_err(|e| e.to_string())?;
                let delay = *library
                    .get::<unsafe extern "C" fn(*mut c_void, *mut c_long) -> c_int>(
                        b"snd_pcm_delay\0",
                    )
                    .map_err(|e| e.to_string())?;
                let params = *library
                    .get::<unsafe extern "C" fn(*mut c_void, *mut c_ulong, *mut c_ulong) -> c_int>(
                        b"snd_pcm_get_params\0",
                    )
                    .map_err(|e| e.to_string())?;
                let pause_pcm = *library
                    .get::<unsafe extern "C" fn(*mut c_void, c_int) -> c_int>(b"snd_pcm_pause\0")
                    .map_err(|e| e.to_string())?;
                let state = *library
                    .get::<Simple>(b"snd_pcm_state\0")
                    .map_err(|e| e.to_string())?;
                let mut pcm = std::ptr::null_mut();
                let result = open(&mut pcm, name.as_ptr(), 0, 1); // playback, nonblocking
                if result < 0 {
                    return Err(CStr::from_ptr(error(result)).to_string_lossy().into_owned());
                }
                let mut sink = Self {
                    buffer_frames: 0,
                    pcm,
                    close,
                    drop_pcm,
                    prepare,
                    write,
                    delay,
                    pause_pcm,
                    state,
                    error,
                    _library: library,
                };
                let format = if cfg!(target_endian = "little") { 2 } else { 3 }; // native S16
                sink.check(set(pcm, format, 3, channels as u32, rate, 1, 100_000))?;
                let mut buffer = 0;
                let mut period = 0;
                sink.check(params(pcm, &mut buffer, &mut period))?;
                sink.buffer_frames =
                    usize::try_from(buffer).map_err(|_| "audio buffer capacity overflow")?;
                Ok(sink)
            }
        }
        fn check(&self, result: c_int) -> Result<(), String> {
            if result >= 0 {
                Ok(())
            } else {
                // SAFETY: ALSA returns a static NUL-terminated error string.
                Err(unsafe { CStr::from_ptr((self.error)(result)) }
                    .to_string_lossy()
                    .into_owned())
            }
        }
        pub(super) fn clear(&mut self) -> Result<(), String> {
            // SAFETY: valid worker-owned PCM; abort queued frames then prepare.
            unsafe {
                self.check((self.drop_pcm)(self.pcm))?;
                self.check((self.prepare)(self.pcm))?;
                Ok(())
            }
        }
        fn state(&self) -> c_int {
            // SAFETY: valid worker-owned PCM; enum values follow pcm.h.
            unsafe { (self.state)(self.pcm) }
        }
        pub(super) fn pause(&mut self, paused: bool) -> Result<(), String> {
            let Some(command) = pause_command(self.state(), paused)? else {
                return Ok(());
            };
            // SAFETY: worker-owned PCM, ALSA preserves the queued frames on
            // supported pause. Failure does not fall back to dropping/draining.
            self.check(unsafe { (self.pause_pcm)(self.pcm, i32::from(command)) })?;
            let state = self.state();
            if state != if paused { PAUSED } else { RUNNING } {
                return Err(format!(
                    "audio pause transition reached unexpected state {state}"
                ));
            }
            Ok(())
        }
        pub(super) fn delay(&self) -> Result<usize, String> {
            let mut frames: c_long = 0;
            // SAFETY: worker-owned PCM and a valid signed snd_pcm_sframes_t output.
            self.check(unsafe { (self.delay)(self.pcm, &mut frames) })?;
            usize::try_from(frames).map_err(|_| "audio device cursor is not representable".into())
        }
        pub(super) fn write(&mut self, pcm: &[i16], channels: usize) -> Result<usize, String> {
            let requested = pcm.len() / channels;
            // SAFETY: interleaved native-endian S16 buffer spans requested frames.
            let result =
                unsafe { (self.write)(self.pcm, pcm.as_ptr().cast(), requested as c_ulong) };
            match result {
                -11 => Ok(0), // EAGAIN, nonblocking retry
                -32 | -86 => {
                    // underrun/suspend; prepare without a blocking resume loop
                    unsafe {
                        self.check((self.prepare)(self.pcm))?;
                    }
                    Ok(0)
                }
                n if n >= 0 && n as usize <= requested => Ok(n as usize),
                n if n < 0 => {
                    self.check(n as c_int)?;
                    unreachable!()
                }
                _ => Err("ALSA returned excessive frame count".into()),
            }
        }
    }
    impl super::checkpoint::DeviceQueue for Sink {
        fn clear(&mut self) -> Result<(), String> {
            Sink::clear(self)
        }
        fn delay(&self) -> Result<usize, String> {
            Sink::delay(self)
        }
        fn pause(&mut self, paused: bool) -> Result<(), String> {
            Sink::pause(self, paused)
        }
        fn capacity(&self) -> usize {
            self.buffer_frames
        }
    }
    impl Drop for Sink {
        fn drop(&mut self) {
            // SAFETY: PCM remains owned here and library is still loaded.
            unsafe {
                (self.drop_pcm)(self.pcm);
                (self.close)(self.pcm);
            }
        }
    }
    #[cfg(test)]
    mod tests {
        use super::*;
        #[test]
        fn fire_audio_pcm_pause_uses_actual_state_and_preserves_prepared_queue() {
            assert_eq!(pause_command(PREPARED, true).unwrap(), None);
            assert_eq!(pause_command(PREPARED, false).unwrap(), None);
            assert_eq!(pause_command(RUNNING, true).unwrap(), Some(true));
            assert_eq!(pause_command(RUNNING, false).unwrap(), None);
            assert_eq!(pause_command(PAUSED, true).unwrap(), None);
            assert_eq!(pause_command(PAUSED, false).unwrap(), Some(false));
            for state in [0, 1, XRUN, 5, SUSPENDED, 8, 1024] {
                assert!(pause_command(state, true).is_err());
            }
            for state in [XRUN, SUSPENDED] {
                assert_eq!(pause_command(state, false).unwrap(), None);
            }
        }
        #[test]
        fn fire_audio_null_prepared_pause_reads_actual_delay_after_accepted_write() {
            if std::env::var_os("FFXI_FIRE_AUDIO_NULL_TEST").is_none() {
                return;
            }
            let mut sink = Sink::open("null", 2, 48000).unwrap();
            assert_eq!(sink.state(), PREPARED);
            sink.pause(true).unwrap();
            // A single accepted frame remains below ALSA's configured start
            // threshold. It must not be mistaken for a RUNNING device.
            assert_eq!(sink.write(&[100, 100], 2).unwrap(), 1);
            assert_eq!(sink.state(), PREPARED);
            let before = sink.delay().unwrap();
            sink.pause(true).unwrap();
            assert_eq!(sink.state(), PREPARED);
            assert_eq!(sink.delay().unwrap(), before);
            sink.pause(false).unwrap();
            assert_eq!(sink.state(), PREPARED);
            assert_eq!(sink.delay().unwrap(), before);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn per_frame_gain_refreshes_never_fill_the_queue_or_refuse_a_start() {
        // A fast check refreshes every live voice's gain each frame while the
        // worker drains only once per period; the refreshes must fold so a
        // later start never depends on how many frames ran in between.
        let mut owned = OwnedCommands::default();
        let ids = [VoiceId(1), VoiceId(2), VoiceId(3)];
        for id in ids {
            owned.live.insert(id);
            owned
                .pending
                .push_back(OwnedCommand::Voice(VoiceCommand::Start(
                    id,
                    vec![1; 8],
                    None,
                    1.,
                )));
        }
        owned
            .pending
            .push_back(OwnedCommand::Voice(VoiceCommand::Stop(VoiceId(3), 30)));
        for frame in 0..10_000 {
            for id in ids {
                assert!(owned.queue_gain(id, frame as f32 / 10_000.));
            }
        }
        assert_eq!(owned.pending.len(), 4, "gains folded into pending starts");
        let mut pool = VoicePool::default();
        let mut gains = Vec::new();
        for command in owned.pending.drain(..) {
            let OwnedCommand::Voice(command) = command else {
                unreachable!()
            };
            if let VoiceCommand::Start(id, _, _, gain) = &command {
                gains.push((*id, *gain));
            }
            pool.command(command);
        }
        assert_eq!(gains, ids.map(|id| (id, 9_999. / 10_000.)));
        // After the worker drained the starts, a refresh queues one gain per
        // voice and later refreshes replace it in place, also across a stop.
        owned
            .pending
            .push_back(OwnedCommand::Voice(VoiceCommand::Stop(VoiceId(1), 30)));
        for frame in 0..10_000 {
            for id in ids {
                assert!(owned.queue_gain(id, frame as f32));
            }
        }
        assert_eq!(owned.pending.len(), 4);
        assert!(matches!(
            owned.pending.back(),
            Some(OwnedCommand::Voice(VoiceCommand::Gain(VoiceId(3), g))) if *g == 9_999.
        ));
        // A capture request is a fence: a gain after it is never moved before it.
        let (reply, _receiver) = mpsc::sync_channel(1);
        owned.pending.push_back(OwnedCommand::Capture {
            ids: BTreeSet::new(),
            reply,
            gate: Arc::new(std::sync::atomic::AtomicU8::new(0)),
        });
        assert!(owned.queue_gain(VoiceId(2), 0.5));
        assert_eq!(owned.pending.len(), 6);
        assert!(matches!(
            owned.pending.back(),
            Some(OwnedCommand::Voice(VoiceCommand::Gain(VoiceId(2), g))) if *g == 0.5
        ));
        owned.staging = true;
        assert!(!owned.queue_gain(VoiceId(2), 0.25));
    }
    /// One 60 Hz event frame at the effects rate.
    const EVENT_FRAME: u64 = 48000 / 60;
    #[test]
    fn event_clock_decides_voice_life_stops_and_the_voice_limit_not_the_wall_clock() {
        for playback in [
            Playback::effects_on_event_clock().unwrap(),
            Playback::checkpointed_effects_on_event_clock().unwrap(),
        ] {
            assert!(playback.on_event_clock());
            playback.set_active(true);
            // A 4800-frame (6 event frames) voice: mixed in 512-frame
            // periods, it leaves the pool in period 10 and the census in 11.
            let short = playback.voice(vec![1; 4800], 1.).unwrap();
            let mut ended = None;
            for frame in 1..=20u64 {
                assert!(playback.advance_clock(EVENT_FRAME));
                if ended.is_none() && !playback.voice_active(short) {
                    ended = Some(frame);
                }
                // Real time passing between event frames changes nothing.
                thread::sleep(Duration::from_millis(1));
            }
            assert_eq!(ended, Some(8), "11 periods = 5632 frames = event frame 8");
            // A voice outlives any wall-clock delay while the event clock holds.
            let held = playback.voice(vec![1; 512], 1.).unwrap();
            thread::sleep(Duration::from_millis(60));
            assert!(playback.voice_active(held), "no event time has passed");
            playback.advance_clock(3 * 512);
            assert!(!playback.voice_active(held));
            // A 30-unit stop is 25 envelope passes of 16 ms (19200 frames) of
            // event time on a looping voice that would otherwise never end.
            let looped = playback.voice_with_loop(vec![1; 512], Some(0), 1.).unwrap();
            playback.advance_clock(512);
            assert!(playback.stop_voice(looped, 30));
            playback.advance_clock(18_944);
            assert!(playback.voice_active(looped), "fade still has a pass left");
            playback.advance_clock(1024);
            assert!(!playback.voice_active(looped));
            // The 64-voice limit: full, a wall-clock wait frees nothing, and
            // event time that ends the voices frees every slot.
            let full: Vec<_> = (0..64)
                .map(|_| playback.voice(vec![1; 1600], 1.).unwrap())
                .collect();
            assert!(playback.voice(vec![1; 1600], 1.).is_none());
            thread::sleep(Duration::from_millis(60));
            assert!(playback.voice(vec![1; 1600], 1.).is_none());
            playback.advance_clock(4 * EVENT_FRAME);
            assert!(full.iter().all(|id| !playback.voice_active(*id)));
            assert!(playback.voice(vec![1; 1600], 1.).is_some());
        }
        // Many short voices across simulated time: one start per event frame
        // for voices that each outlive the limit's worth of frames. The
        // accepted/refused pattern is a function of event frames alone, with
        // or without wall-clock stalls between frames.
        let pattern = |stall: bool| {
            let playback = Playback::effects_on_event_clock().unwrap();
            playback.set_active(true);
            (0..400u64)
                .map(|frame| {
                    let length = 48000 + (frame as usize % 7) * 4000;
                    let started = playback.voice(vec![1; length], 1.).is_some();
                    playback.advance_clock(EVENT_FRAME);
                    if stall && frame % 50 == 0 {
                        thread::sleep(Duration::from_millis(20));
                    }
                    started
                })
                .collect::<Vec<_>>()
        };
        let fast = pattern(false);
        assert_eq!(fast, pattern(true));
        let refused = fast.iter().filter(|s| !**s).count();
        assert!(refused > 0 && refused < 400, "limit reached and recovered");
        assert!(fast[..64].iter().all(|s| *s), "first 64 starts fit");
        // Device-paced streams ignore the event clock.
        assert!(!Playback {
            identity: 0,
            controls: Playback::effects_on_event_clock().unwrap().controls.clone(),
            worker: None,
            rate: 48000,
            clocked: None,
        }
        .advance_clock(512));
    }
    #[test]
    fn music_volume_scales_the_music_but_not_the_one_shots() {
        // An event BGM volume change (ops 0x5D / 0x5C A0) lowers the music
        // under the stream volume; caller PCM keeps its level.
        let music = Music {
            rate: 48000,
            channels: 2,
            loop_start: None,
            samples: vec![1000, -1000, 1000, -1000],
        };
        let (sender, pending) = mpsc::sync_channel(8);
        let mut mixer = Mixer::new();
        sender.send((0, Shot::Pcm(vec![50, 50]))).unwrap();
        mixer.receive(&pending, 0, 48000, true);
        assert_eq!(
            mixer.render_scaled(Some(&music), 100, 100, 2, 2),
            mixer.render(Some(&music), 100, 2, 2)
        );
        assert_eq!(
            mixer.render_scaled(Some(&music), 50, 100, 2, 2),
            [550, -450, 550, -450]
        );
        assert_eq!(
            mixer.render_scaled(Some(&music), 0, 100, 2, 2),
            [50, 50, 50, 50]
        );
        let playback = Playback::effects_on_event_clock().unwrap();
        assert_eq!(playback.music_volume(), 100);
        playback.set_music_volume(140);
        assert_eq!(playback.music_volume(), 100, "bounded");
        playback.set_music_volume(25);
        assert_eq!(playback.music_volume(), 25);
    }
    #[test]
    fn effects_and_voice_gains_scale_only_their_own_part() {
        // re693 Settings: effects scale the cue/PCM one-shots, voice scales
        // the owned voice pool; 100 everywhere is the unscaled mix.
        let music = Music {
            rate: 48000,
            channels: 2,
            loop_start: None,
            samples: vec![1000, -1000, 1000, -1000],
        };
        let (sender, pending) = mpsc::sync_channel(8);
        let mut mixer = Mixer::new();
        sender.send((0, Shot::Pcm(vec![50, 50]))).unwrap();
        mixer.receive(&pending, 0, 48000, true);
        mixer
            .owned
            .command(VoiceCommand::Start(VoiceId(1), vec![200; 4], None, 1.));
        let full = mixer.render_mixed(Some(&music), [100, 100, 100], 100, 2, 2);
        assert_eq!(full, mixer.render(Some(&music), 100, 2, 2));
        let owned = full[0] - 1050;
        assert!(owned > 0, "the owned voice sounds");
        assert_eq!(
            mixer.render_mixed(Some(&music), [100, 0, 100], 100, 2, 2)[0],
            1000 + owned
        );
        assert_eq!(
            mixer.render_mixed(Some(&music), [100, 100, 0], 100, 2, 2)[0],
            1050
        );
        assert_eq!(
            mixer.render_mixed(Some(&music), [0, 100, 50], 100, 2, 2)[0],
            50 + owned / 2
        );
        let playback = Playback::effects_on_event_clock().unwrap();
        assert_eq!(
            (playback.effects_volume(), playback.voice_volume()),
            (100, 100)
        );
        playback.set_effects_volume(250);
        playback.set_voice_volume(40);
        assert_eq!(
            (playback.effects_volume(), playback.voice_volume()),
            (100, 40)
        );
    }
    #[test]
    fn mixer_plays_caller_pcm_on_every_channel_and_drops_it_when_inactive() {
        let (sender, pending) = mpsc::sync_channel(8);
        let mut mixer = Mixer::new();
        sender.send((0, Shot::Pcm(vec![100, -200, 300]))).unwrap();
        mixer.receive(&pending, 0, 48000, true);
        assert_eq!(
            mixer.render(None, 100, 2, 4),
            [100, 100, -200, -200, 300, 300, 0, 0]
        );
        mixer.advance(None, 3);
        assert!(mixer.voices.is_empty());
        sender.send((0, Shot::Pcm(vec![5]))).unwrap();
        mixer.receive(&pending, 0, 48000, false);
        assert!(mixer.voices.is_empty());
    }
    #[test]
    fn mixer_preserves_partial_writes_bounds_voices_and_saturates() {
        let music = Music {
            rate: 48000,
            channels: 2,
            loop_start: None,
            samples: vec![32000, -32000],
        };
        let mut mixer = Mixer::new();
        for _ in 0..20 {
            mixer.cue(Cue::Heal, 48000);
        }
        assert_eq!(mixer.voices.len(), 8);
        let first = mixer.render(Some(&music), 100, 2, 512);
        assert_eq!(first, mixer.render(Some(&music), 100, 2, 512));
        assert!(first.contains(&i16::MAX));
        assert!(first.contains(&i16::MIN));
        mixer.advance(Some(&music), 17);
        let rest = mixer.render(Some(&music), 100, 2, 495);
        assert_eq!(rest, first[34..]);
        assert_eq!(mixer.render(Some(&music), 0, 2, 8), vec![0; 16]);
        mixer.advance(None, 48000);
        assert!(mixer.voices.is_empty());
        assert_eq!(mixer.render(None, 100, 2, 16), vec![0; 32]);
    }
    #[test]
    fn cancellation_drops_old_generations_preserves_music_and_accepts_new_cues() {
        let (sender, pending) = mpsc::sync_channel(8);
        let mut mixer = Mixer::new();
        sender.send((0, Shot::Cue(Cue::Strike))).unwrap();
        mixer.receive(&pending, 0, 48000, true);
        assert_eq!(mixer.voices.len(), 1);
        mixer.cursor.frame = 17;
        sender.send((0, Shot::Cue(Cue::Victory))).unwrap();
        sender.send((1, Shot::Cue(Cue::Heal))).unwrap();
        mixer.receive(&pending, 1, 48000, true);
        assert_eq!(mixer.cursor.frame, 17);
        assert_eq!(mixer.voices.len(), 1);
        assert_eq!(
            mixer.voices[0].samples,
            crate::cues::synth(Cue::Heal, 48000)
        );
        sender.send((1, Shot::Cue(Cue::Downed))).unwrap();
        mixer.receive(&pending, 1, 48000, false);
        assert!(mixer.voices.is_empty());
        mixer.receive(&pending, 1, 48000, true);
        assert!(mixer.voices.is_empty());
    }
    #[test]
    fn effect_only_null_sink_gates_and_writes_without_music() {
        if std::env::var("FFXI_TEST_AUDIO").is_err() {
            return;
        }
        let playback = Playback::effects("null".into()).unwrap();
        assert!(!playback.cue(Cue::Strike));
        playback.set_active(true);
        assert!(playback.cue(Cue::Heal));
        thread::sleep(Duration::from_millis(80));
        assert!(!playback.failed());
        assert!(playback.frames_written() >= 512);
        playback.set_active(false);
        assert!(!playback.cue(Cue::Downed));
        thread::sleep(Duration::from_millis(30));
        let stopped = playback.frames_written();
        thread::sleep(Duration::from_millis(30));
        assert_eq!(stopped, playback.frames_written());
    }
    #[test]
    fn partial_writes_loop_and_volume_keep_channels_and_position() {
        let music = Music {
            rate: 48000,
            channels: 2,
            loop_start: None,
            samples: vec![100, -100, 300, -300, 500, -500],
        };
        let mut cursor = Cursor { frame: 2 };
        assert_eq!(
            cursor.render(&music, 50, 4),
            [250, -250, 50, -50, 150, -150, 250, -250]
        );
        cursor.advance(&music, 1); // short write only consumes the accepted frame
        assert_eq!(cursor.frame, 0);
        assert_eq!(cursor.render(&music, 0, 2), [0; 4]);
        assert_eq!(cursor.frame, 0);
        assert_eq!(cursor.render(&music, 200, 1), [100, -100]);
        let looped = Music {
            loop_start: Some(1),
            ..music
        };
        cursor.frame = 2;
        assert_eq!(
            cursor.render(&looped, 100, 3),
            [500, -500, 300, -300, 500, -500]
        );
        cursor.advance(&looped, 3);
        assert_eq!(cursor.frame, 1);
    }
    #[test]
    fn fit_resamples_maps_channels_and_scales_the_loop() {
        let mono = Music {
            rate: 24000,
            channels: 1,
            loop_start: Some(2),
            samples: vec![0, 100, 200, 300],
        };
        let fitted = fit(&mono, 48000, 2);
        assert_eq!(
            (fitted.rate, fitted.channels, fitted.loop_start),
            (48000, 2, Some(4))
        );
        assert_eq!(&fitted.samples[..6], &[0, 0, 50, 50, 100, 100]);
        assert!(fitted.validate().is_ok());
        let same = fit(&fitted, 48000, 2);
        assert_eq!(same, fitted);
    }
    #[test]
    fn a_track_without_loop_reports_its_end() {
        let music = Music {
            rate: 48000,
            channels: 2,
            loop_start: None,
            samples: vec![1; 8],
        };
        let mut mixer = Mixer::new();
        assert!(!mixer.advance(Some(&music), 3));
        assert!(mixer.advance(Some(&music), 1));
        let looped = Music {
            loop_start: Some(0),
            ..music
        };
        assert!(!mixer.advance(Some(&looped), 9));
    }
    #[test]
    fn malformed_pcm_never_opens_a_device() {
        assert!(Playback::start(
            Music {
                rate: 48000,
                channels: 2,
                loop_start: None,
                samples: vec![1]
            },
            "null".into()
        )
        .is_err());
    }
    #[test]
    fn native_null_sink_pauses_resumes_and_stops() {
        let Ok(_) = std::env::var("FFXI_TEST_AUDIO") else {
            return;
        };
        let playback = Playback::start(
            Music {
                rate: 48000,
                channels: 2,
                loop_start: None,
                samples: vec![0; 1024],
            },
            "null".into(),
        )
        .unwrap();
        thread::sleep(Duration::from_millis(30));
        assert_eq!(playback.frames_written(), 0);
        playback.set_active(true);
        thread::sleep(Duration::from_millis(80));
        assert!(!playback.failed());
        assert!(playback.frames_written() >= 512);
        playback.set_active(false);
        thread::sleep(Duration::from_millis(30));
        let stopped = playback.frames_written();
        thread::sleep(Duration::from_millis(30));
        assert_eq!(playback.frames_written(), stopped);
        playback.set_active(true);
        thread::sleep(Duration::from_millis(40));
        assert!(playback.frames_written() > stopped);
    }
    #[test]
    fn owned_voice_null_backend_overlap_pause_and_scoped_stop() {
        if std::env::var("FFXI_TEST_AUDIO").is_err() {
            return;
        }
        let playback = Playback::effects("null".into()).unwrap();
        assert!(playback.voice(vec![1; 48000], 1.).is_none());
        playback.set_active(true);
        let a = playback.voice(vec![1; 48000], 1.).unwrap();
        assert!(playback
            .voice_with_loop(vec![1; 480], Some(480), 1.)
            .is_none());
        let b = playback
            .voice_with_loop(vec![1; 480], Some(120), 1.)
            .unwrap();
        assert_ne!(a, b);
        assert!(
            playback.voice_active(a),
            "pending request already represented in census"
        );
        assert!(playback.stop_voice(a, 30));
        thread::sleep(Duration::from_millis(80));
        playback.set_active(false);
        thread::sleep(Duration::from_millis(40));
        let frame = playback.frames_written();
        thread::sleep(Duration::from_millis(450));
        assert_eq!(playback.frames_written(), frame);
        assert!(
            playback.voice_active(a),
            "pause freezes stop-envelope passes"
        );
        playback.set_active(true);
        thread::sleep(Duration::from_millis(450));
        assert!(!playback.voice_active(a));
        assert!(
            playback.voice_active(b),
            "independently owned source loop survives multiple EOFs and another voice stop"
        );
        assert!(playback.stop_voice(b, 0));
        thread::sleep(Duration::from_millis(60));
        assert!(!playback.voice_active(b));
    }
}
