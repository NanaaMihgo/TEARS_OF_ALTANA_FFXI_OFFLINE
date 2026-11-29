//! FIFO fences and detached restore transactions for a dedicated owned stream.
use super::*;
use crate::voices::checkpoint::{
    PcmIdentity, Prepared, RestoreResource, Row, Snapshot, MAX_QUEUED_FRAMES, MAX_VOICES,
};
use std::{collections::BTreeMap, sync::atomic::AtomicU8, time::Duration};

#[derive(Debug, PartialEq, Eq)]
pub enum CaptureFailure {
    CensusChanged,
    Other(String),
}
impl std::fmt::Display for CaptureFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::CensusChanged => {
                f.write_str("voice capture census differs from live or queued owners")
            }
            Self::Other(error) => f.write_str(error),
        }
    }
}
pub struct CaptureTicket {
    reply: Receiver<Result<Snapshot, CaptureFailure>>,
    stream: std::sync::Weak<Controls>,
    released: AtomicBool,
    taken: AtomicBool,
    gate: Arc<AtomicU8>,
}
impl CaptureTicket {
    pub fn try_take(&self) -> Result<Option<Snapshot>, String> {
        self.try_take_classified()
            .map_err(|error| error.to_string())
    }
    pub fn try_take_classified(&self) -> Result<Option<Snapshot>, CaptureFailure> {
        if self.released.load(Ordering::Acquire) || self.taken.load(Ordering::Acquire) {
            return Err(CaptureFailure::Other(
                "audio capture was released or already taken".into(),
            ));
        }
        ticket_live(&self.stream).map_err(CaptureFailure::Other)?;
        match self.reply.try_recv() {
            Ok(result) => {
                self.taken.store(true, Ordering::Release);
                if result.is_err() {
                    self.release();
                }
                result.map(Some)
            }
            Err(mpsc::TryRecvError::Empty) => Ok(None),
            Err(mpsc::TryRecvError::Disconnected) => {
                self.release();
                Err(CaptureFailure::Other(
                    "audio capture worker disconnected".into(),
                ))
            }
        }
    }
    fn release(&self) {
        if !self.released.swap(true, Ordering::AcqRel) {
            self.gate.store(2, Ordering::Release);
            if let Some(stream) = self.stream.upgrade() {
                stream.capture_busy.store(false, Ordering::Release);
            }
        }
    }
    /// Explicit save commit/abort. The snapshot alone does not release its
    /// worker/device freeze; Drop also resumes, so abandoned captures cannot hang.
    pub fn resume(&self) {
        self.release();
    }
}
impl Drop for CaptureTicket {
    fn drop(&mut self) {
        self.release();
    }
}
pub struct RestoreTicket {
    reply: Receiver<Result<ReadyRestore, String>>,
    stream: std::sync::Weak<Controls>,
}
impl RestoreTicket {
    pub fn try_take(&self) -> Result<Option<ReadyRestore>, String> {
        ticket_live(&self.stream)?;
        match self.reply.try_recv() {
            Ok(result) => result.map(Some),
            Err(mpsc::TryRecvError::Empty) => Ok(None),
            Err(mpsc::TryRecvError::Disconnected) => {
                Err("audio restore worker disconnected".into())
            }
        }
    }
}
fn ticket_live(stream: &std::sync::Weak<Controls>) -> Result<(), String> {
    let state = stream.upgrade().ok_or("audio ticket stream retired")?;
    if state.stop.load(Ordering::Acquire) || state.failed.load(Ordering::Acquire) {
        return Err("audio ticket stream retired or failed".into());
    }
    Ok(())
}
pub struct ReadyRestore {
    stream: u64,
    mapping: Vec<(VoiceId, VoiceId)>,
    gate: Arc<AtomicU8>,
}
impl ReadyRestore {
    pub fn stream(&self) -> u64 {
        self.stream
    }
    pub fn mapping(&self) -> &[(VoiceId, VoiceId)] {
        &self.mapping
    }
    /// The worker already validated and reserved the whole batch. Commit is a
    /// nonblocking publication signal; subsequent device failure is reported
    /// through Playback::failed just like ordinary runtime device failure.
    pub fn commit(self) {
        self.gate.store(1, Ordering::Release);
    }
}
impl Drop for ReadyRestore {
    fn drop(&mut self) {
        let _ = self
            .gate
            .compare_exchange(0, 2, Ordering::AcqRel, Ordering::Acquire);
    }
}
pub(super) enum OwnedCommand {
    Voice(VoiceCommand),
    Capture {
        ids: BTreeSet<VoiceId>,
        reply: SyncSender<Result<Snapshot, CaptureFailure>>,
        gate: Arc<AtomicU8>,
    },
    Stage {
        prepared: Prepared,
        mapping: Vec<(VoiceId, VoiceId)>,
        reply: SyncSender<Result<ReadyRestore, String>>,
    },
}
impl Playback {
    pub fn restore_committed(&self) -> bool {
        !self.failed() && self.controls.restore_committed.load(Ordering::Acquire)
    }
    pub fn capture_voices(&self, ids: &[VoiceId]) -> Result<CaptureTicket, String> {
        if !self.controls.checkpointable || self.failed() || ids.len() > MAX_VOICES {
            return Err("stream cannot capture exact owned voice state".into());
        }
        let census: BTreeSet<_> = ids.iter().copied().collect();
        if census.len() != ids.len() {
            return Err("duplicate requested voice".into());
        }
        let (reply, receiver) = mpsc::sync_channel(1);
        self.controls
            .capture_busy
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .map_err(|_| "an audio capture ticket is already outstanding")?;
        let ticket = CaptureTicket {
            reply: receiver,
            stream: Arc::downgrade(&self.controls),
            released: AtomicBool::new(false),
            taken: AtomicBool::new(false),
            gate: Arc::new(AtomicU8::new(0)),
        };
        let mut owned = self
            .controls
            .owned
            .lock()
            .map_err(|_| "audio control poisoned")?;
        if owned.pending.len() >= 128 || owned.staging {
            return Err("audio control FIFO unavailable".into());
        }
        owned.pending.push_back(OwnedCommand::Capture {
            ids: census,
            reply,
            gate: ticket.gate.clone(),
        });
        Ok(ticket)
    }
    pub fn stage_voices(
        &self,
        snapshot: Snapshot,
        resources: Vec<RestoreResource>,
    ) -> Result<RestoreTicket, String> {
        if !self.controls.checkpointable || self.failed() || snapshot.rate() != self.rate {
            return Err("stream cannot restore exact owned voice state".into());
        }
        let prepared = Prepared::new(snapshot, resources)?;
        let (reply, receiver) = mpsc::sync_channel(1);
        let mut owned = self
            .controls
            .owned
            .lock()
            .map_err(|_| "audio control poisoned")?;
        if owned.staging
            || !owned.live.is_empty()
            || !owned.pending.is_empty()
            || self.controls.frames.load(Ordering::Acquire) != 0
            || self.controls.active.load(Ordering::Acquire)
        {
            return Err("voice restore requires a fresh inactive dedicated stream".into());
        }
        let mut mapping = Vec::with_capacity(prepared.snapshot.rows.len());
        for row in &prepared.snapshot.rows {
            owned.next = owned
                .next
                .checked_add(1)
                .filter(|id| *id <= 0x7fff_ffff)
                .ok_or("fresh voice ID exhaustion")?;
            mapping.push((row.id, VoiceId(owned.next)));
        }
        owned.staging = true;
        owned.pending.push_back(OwnedCommand::Stage {
            prepared,
            mapping,
            reply,
        });
        Ok(RestoreTicket {
            reply: receiver,
            stream: Arc::downgrade(&self.controls),
        })
    }
}
pub(super) type Contributions = BTreeMap<VoiceId, (PcmIdentity, Vec<i16>)>;
struct Chunk {
    frames: usize,
    master: u8,
    voices: Contributions,
}
#[derive(Default)]
struct History {
    chunks: VecDeque<Chunk>,
    frames: usize,
    lost_owners: BTreeSet<VoiceId>,
}
impl History {
    fn trim(&mut self, remaining: usize) {
        if remaining <= self.frames {
            self.lost_owners.clear();
        }
        let mut discard = self.frames.saturating_sub(remaining);
        while discard > 0 {
            let Some(front) = self.chunks.front_mut() else {
                break;
            };
            let n = front.frames.min(discard);
            if n == front.frames {
                self.chunks.pop_front();
            } else {
                front.frames -= n;
                front.voices.retain(|_, (_, samples)| {
                    let consumed = n.min(samples.len());
                    samples.drain(..consumed);
                    !samples.is_empty()
                });
            }
            discard -= n;
            self.frames -= n;
        }
    }
    fn push(&mut self, frames: usize, master: u8, mut voices: Contributions) {
        if frames == 0 {
            return;
        }
        for (_, samples) in voices.values_mut() {
            samples.truncate(frames);
        }
        self.frames += frames;
        self.chunks.push_back(Chunk {
            frames,
            master,
            voices,
        });
        while self.frames > MAX_QUEUED_FRAMES || self.chunks.len() > 128 {
            if let Some(old) = self.chunks.pop_front() {
                self.frames -= old.frames;
                self.lost_owners.extend(old.voices.keys());
            }
        }
    }
    fn ids(&self) -> BTreeSet<VoiceId> {
        self.chunks
            .iter()
            .flat_map(|chunk| chunk.voices.keys().copied())
            .chain(self.lost_owners.iter().copied())
            .collect()
    }
    #[allow(clippy::too_many_arguments)] // One atomic worker/device boundary.
    fn snapshot(
        &self,
        ids: &BTreeSet<VoiceId>,
        pool: &mut VoicePool,
        controls: &Controls,
        revision: u64,
        delay: usize,
        elapsed: Duration,
        rate: u32,
    ) -> Result<Snapshot, CaptureFailure> {
        if delay > self.frames || delay > MAX_QUEUED_FRAMES {
            return Err(CaptureFailure::Other(
                "audio device queue exceeds retained provenance".into(),
            ));
        }
        let mut rows = pool.checkpoint_rows();
        let census: BTreeSet<_> = rows.keys().copied().chain(self.ids()).collect();
        if &census != ids {
            return Err(CaptureFailure::CensusChanged);
        }
        let mut skipped = self.frames - delay;
        let mut offset = 0;
        let mut queued_master = Vec::with_capacity(delay);
        for chunk in &self.chunks {
            let skip = skipped.min(chunk.frames);
            skipped -= skip;
            let count = chunk.frames - skip;
            if count == 0 {
                continue;
            }
            queued_master.resize(queued_master.len() + count, chunk.master);
            for (id, (pcm, samples)) in &chunk.voices {
                if skip >= samples.len() {
                    continue;
                }
                let samples = &samples[skip..];
                let row = rows.entry(*id).or_insert_with(|| Row {
                    id: *id,
                    pcm: *pcm,
                    cursor: None,
                    queued: Vec::new(),
                });
                if row.pcm != *pcm {
                    return Err(CaptureFailure::Other(
                        "voice resource changed within device queue".into(),
                    ));
                }
                row.queued.resize(offset, 0);
                row.queued.extend(samples);
            }
            offset += count;
        }
        let result = Snapshot {
            stream: controls.identity,
            revision,
            rate,
            envelope_ns: elapsed
                .as_nanos()
                .try_into()
                .map_err(|_| CaptureFailure::Other("invalid envelope phase".into()))?,
            master: controls.volume.load(Ordering::Relaxed).min(100) as u8,
            queued_master,
            rows: rows.into_values().collect(),
        };
        result.validate().map_err(CaptureFailure::Other)?;
        Ok(result)
    }
}
struct Staged {
    pool: VoicePool,
    snapshot: Snapshot,
    gate: Arc<AtomicU8>,
}
struct Prime {
    snapshot: Snapshot,
    at: usize,
}
#[derive(Default)]
pub(super) struct Service {
    history: History,
    revision: u64,
    staged: Option<Staged>,
    prime: Option<Prime>,
    frozen: Option<Arc<AtomicU8>>,
}
pub(super) trait DeviceQueue {
    fn clear(&mut self) -> Result<(), String>;
    fn delay(&self) -> Result<usize, String>;
    fn pause(&mut self, paused: bool) -> Result<(), String>;
    fn capacity(&self) -> usize;
}
impl Service {
    pub(super) fn frozen(&self) -> bool {
        self.frozen.is_some()
    }
    pub(super) fn priming(&self) -> bool {
        self.prime.is_some()
    }
    pub(super) fn ready_to_run(&self) -> bool {
        self.staged.is_none() && self.frozen.is_none()
    }
    pub(super) fn received(
        &mut self,
        controls: &Controls,
        pool: &mut VoicePool,
        device: &mut impl DeviceQueue,
        elapsed: &mut Duration,
        rate: u32,
    ) -> Result<(), String> {
        if let Some(gate) = &self.frozen {
            if gate.load(Ordering::Acquire) != 2 {
                return Ok(());
            }
            if controls.active.load(Ordering::Acquire) {
                device.pause(false)?;
            }
            self.frozen = None;
        }
        let delay = if controls.checkpointable {
            device.delay()
        } else {
            Ok(0)
        };
        if let Ok(delay) = &delay {
            self.history.trim(*delay);
        }
        let mut owned = controls
            .owned
            .lock()
            .map_err(|_| "audio controls poisoned")?;
        while let Some(command) = owned.pending.pop_front() {
            self.revision = self
                .revision
                .checked_add(1)
                .ok_or("audio worker revision exhausted")?;
            match command {
                OwnedCommand::Voice(command) => pool.command(command),
                OwnedCommand::Capture { ids, reply, gate } => {
                    let result = if gate.load(Ordering::Acquire) == 2 {
                        Err(CaptureFailure::Other("audio capture canceled".into()))
                    } else if self.prime.is_some() || self.staged.is_some() {
                        Err(CaptureFailure::Other(
                            "audio continuation still staging or priming".into(),
                        ))
                    } else {
                        device
                            .pause(true)
                            .and_then(|_| device.delay())
                            .map_err(CaptureFailure::Other)
                            .and_then(|delay| {
                                self.history.trim(delay);
                                self.history.snapshot(
                                    &ids,
                                    pool,
                                    controls,
                                    self.revision,
                                    delay,
                                    *elapsed,
                                    rate,
                                )
                            })
                    };
                    let result = result.and_then(|snapshot| {
                        gate.compare_exchange(0, 1, Ordering::AcqRel, Ordering::Acquire)
                            .map_err(|_| {
                                CaptureFailure::Other(
                                    "audio capture canceled during device fence".into(),
                                )
                            })?;
                        self.frozen = Some(gate);
                        Ok(snapshot)
                    });
                    if result.is_err() && controls.active.load(Ordering::Acquire) {
                        device.pause(false)?;
                    }
                    let _ = reply.try_send(result);
                    if self.frozen.is_some() {
                        break;
                    }
                }
                OwnedCommand::Stage {
                    prepared,
                    mapping,
                    reply,
                } => {
                    let result = (|| {
                        if self.history.frames != 0
                            || pool.ids().next().is_some()
                            || self.staged.is_some()
                            || controls.frames.load(Ordering::Acquire) != 0
                            || controls.active.load(Ordering::Acquire)
                            || prepared.snapshot.queued_frames() > device.capacity()
                        {
                            return Err("audio destination is no longer fresh".into());
                        }
                        let (pool, snapshot) = prepared.pool(&mapping)?;
                        let gate = Arc::new(AtomicU8::new(0));
                        self.staged = Some(Staged {
                            pool,
                            snapshot,
                            gate: gate.clone(),
                        });
                        Ok(ReadyRestore {
                            stream: controls.identity,
                            mapping,
                            gate,
                        })
                    })();
                    if result.is_err() {
                        owned.staging = false;
                    }
                    let _ = reply.try_send(result);
                }
            }
        }
        let mut committed = false;
        if let Some(staged) = self.staged.take() {
            match staged.gate.load(Ordering::Acquire) {
                0 => self.staged = Some(staged),
                1 => {
                    *elapsed = Duration::from_nanos(u64::from(staged.snapshot.envelope_ns));
                    owned.pcm_samples = staged
                        .snapshot
                        .rows
                        .iter()
                        .map(|row| (row.id, row.pcm.frames as usize))
                        .collect();
                    *pool = staged.pool;
                    if staged.snapshot.queued_frames() != 0 {
                        self.prime = Some(Prime {
                            snapshot: staged.snapshot,
                            at: 0,
                        });
                    }
                    owned.staging = false;
                    committed = true;
                }
                _ => owned.staging = false,
            }
        }
        owned.live = pool
            .ids()
            .chain(self.history.ids())
            .chain(self.prime.iter().flat_map(|p| {
                p.snapshot
                    .rows
                    .iter()
                    .filter(|r| p.at < r.queued.len())
                    .map(|r| r.id)
            }))
            .collect();
        let live = owned.live.clone();
        owned.pcm_samples.retain(|id, _| live.contains(id));
        if committed {
            controls.restore_committed.store(true, Ordering::Release);
        }
        Ok(())
    }
    pub(super) fn prime_pcm(
        &self,
        channels: usize,
        muted: bool,
    ) -> Option<(Vec<i16>, Contributions, u8)> {
        let prime = self.prime.as_ref()?;
        // Preserve an exact master-gain run; a partial ALSA write will retain
        // only the accepted prefix and retry the remainder with the same gain.
        let gain = prime.snapshot.queued_master[prime.at];
        let count = prime.snapshot.queued_master[prime.at..]
            .iter()
            .take(512)
            .take_while(|value| **value == gain)
            .count();
        let voices: Contributions = prime
            .snapshot
            .rows
            .iter()
            .filter(|row| prime.at < row.queued.len())
            .map(|row| {
                (
                    row.id,
                    (
                        row.pcm,
                        row.queued[prime.at..row.queued.len().min(prime.at + count)].to_vec(),
                    ),
                )
            })
            .collect();
        let pcm = (0..count)
            .flat_map(|frame| {
                let sum: i64 = voices
                    .values()
                    .map(|(_, samples)| i64::from(samples.get(frame).copied().unwrap_or(0)))
                    .sum();
                let value = if muted {
                    0
                } else {
                    (sum * i64::from(gain) / 100).clamp(i16::MIN as i64, i16::MAX as i64) as i16
                };
                std::iter::repeat_n(value, channels)
            })
            .collect();
        Some((pcm, voices, if muted { 0 } else { gain }))
    }
    pub(super) fn written(
        &mut self,
        frames: usize,
        master: u8,
        voices: Contributions,
        priming: bool,
    ) -> Result<(), String> {
        self.revision = self
            .revision
            .checked_add(1)
            .ok_or("audio worker revision exhausted")?;
        self.history.push(frames, master, voices);
        if priming {
            if let Some(prime) = &mut self.prime {
                prime.at += frames;
                if prime.at == prime.snapshot.queued_frames() {
                    self.prime = None;
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    struct FakeQueue {
        delay: usize,
        paused: bool,
        fail_pause: bool,
    }
    impl DeviceQueue for FakeQueue {
        fn clear(&mut self) -> Result<(), String> {
            self.delay = 0;
            self.paused = false;
            Ok(())
        }
        fn delay(&self) -> Result<usize, String> {
            Ok(self.delay)
        }
        fn capacity(&self) -> usize {
            4800
        }
        fn pause(&mut self, paused: bool) -> Result<(), String> {
            if paused && self.fail_pause {
                return Err("fixture pause unsupported".into());
            }
            self.paused = paused;
            Ok(())
        }
    }
    fn controls() -> Arc<Controls> {
        let (cues, _) = mpsc::sync_channel(8);
        Arc::new(Controls {
            identity: 41,
            checkpointable: true,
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
        })
    }
    fn playback(controls: Arc<Controls>) -> Playback {
        Playback {
            identity: controls.identity,
            controls,
            worker: None,
            rate: 48000,
            clocked: None,
        }
    }
    fn service(
        s: &mut Service,
        c: &Controls,
        p: &mut VoicePool,
        delay: usize,
        phase: &mut Duration,
    ) {
        s.received(
            c,
            p,
            &mut FakeQueue {
                delay,
                paused: false,
                fail_pause: false,
            },
            phase,
            48000,
        )
        .unwrap();
    }
    #[test]
    fn fire_audio_fifo_fence_keeps_original_queued_pcm_after_gain_stop_and_pool_eof() {
        let c = controls();
        let audio = playback(c.clone());
        let mut p = VoicePool::default();
        let mut s = Service::default();
        let mut phase = Duration::from_nanos(3_000_001);
        c.owned
            .lock()
            .unwrap()
            .pending
            .push_back(OwnedCommand::Voice(VoiceCommand::Start(
                VoiceId(1),
                vec![100, 200, 300, 400],
                None,
                1.,
            )));
        service(&mut s, &c, &mut p, 0, &mut phase);
        let original = p.contributions(512);
        s.written(4, 35, original, false).unwrap();
        p.advance(4);
        assert!(p.ids().next().is_none());
        service(&mut s, &c, &mut p, 3, &mut phase);
        assert!(
            audio.voice_active(VoiceId(1)),
            "queued owner survives pool EOF"
        );
        assert!(audio.stop_voice(VoiceId(1), 0));
        let ticket = audio.capture_voices(&[VoiceId(1)]).unwrap();
        assert!(audio.voice_gain(VoiceId(1), 0.2));
        service(&mut s, &c, &mut p, 3, &mut phase);
        let captured = ticket.try_take().unwrap().unwrap();
        assert_eq!(captured.rows[0].queued, [200, 300, 400]);
        assert!(captured.rows[0].cursor.is_none());
        assert_eq!(captured.envelope_ns, 3_000_001);
        assert_eq!(captured.queued_master, [35; 3]);
        service(&mut s, &c, &mut p, 0, &mut phase);
        assert!(
            audio.voice_active(VoiceId(1)),
            "source lease freezes queue/census until explicit save commit or abort"
        );
        ticket.resume();
        service(&mut s, &c, &mut p, 0, &mut phase);
        assert!(!audio.voice_active(VoiceId(1)));
    }
    #[test]
    fn fire_audio_stage_is_detached_until_commit_and_primes_actual_partial_writes() {
        let old = controls();
        let mut p = VoicePool::default();
        let mut s = Service::default();
        let mut phase = Duration::from_nanos(12345);
        old.owned
            .lock()
            .unwrap()
            .pending
            .push_back(OwnedCommand::Voice(VoiceCommand::Start(
                VoiceId(3),
                vec![100, 200, 300, 400],
                Some(1),
                1.,
            )));
        service(&mut s, &old, &mut p, 0, &mut phase);
        let source = p.contributions(4);
        s.written(4, 35, source, false).unwrap();
        p.advance(4);
        let ids = [VoiceId(3)].into_iter().collect();
        let captured = s
            .history
            .snapshot(&ids, &mut p, &old, 7, 3, phase, 48000)
            .unwrap();
        let new = controls();
        let audio = playback(new.clone());
        let ticket = audio
            .stage_voices(
                captured.clone(),
                vec![RestoreResource {
                    saved: VoiceId(3),
                    samples: vec![100, 200, 300, 400],
                    loop_start: Some(1),
                }],
            )
            .unwrap();
        let mut cold = VoicePool::default();
        let mut worker = Service::default();
        let mut cold_phase = Duration::ZERO;
        service(&mut worker, &new, &mut cold, 0, &mut cold_phase);
        let ready = ticket.try_take().unwrap().unwrap();
        assert_eq!(ready.mapping(), [(VoiceId(3), VoiceId(1))]);
        assert!(cold.ids().next().is_none());
        assert!(!worker.ready_to_run());
        ready.commit();
        service(&mut worker, &new, &mut cold, 0, &mut cold_phase);
        assert_eq!(cold_phase, phase);
        assert_eq!(
            (0..8).map(|n| cold.sample(n)).collect::<Vec<_>>(),
            (0..8).map(|n| p.sample(n)).collect::<Vec<_>>()
        );
        let (pcm, contributions, gain) = worker.prime_pcm(2, false).unwrap();
        assert_eq!(pcm, [70, 70, 105, 105, 140, 140]);
        worker.written(1, gain, contributions, true).unwrap();
        let (pcm, contributions, gain) = worker.prime_pcm(2, false).unwrap();
        assert_eq!(pcm, [105, 105, 140, 140]);
        worker.written(2, gain, contributions, true).unwrap();
        assert!(!worker.priming());
        assert_eq!(
            (0..8).map(|n| cold.sample(n)).collect::<Vec<_>>(),
            (0..8).map(|n| p.sample(n)).collect::<Vec<_>>(),
            "prefix priming never advances already-saved frontier"
        );
        let wrong = audio.stage_voices(captured, vec![]);
        assert!(wrong.is_err());
    }
    #[test]
    fn fire_audio_missing_history_census_and_retired_tickets_refuse_explicitly() {
        let c = controls();
        let audio = playback(c.clone());
        let mut p = VoicePool::default();
        let mut s = Service::default();
        let mut phase = Duration::ZERO;
        let ticket = audio.capture_voices(&[VoiceId(1)]).unwrap();
        service(&mut s, &c, &mut p, 0, &mut phase);
        assert_eq!(
            ticket.try_take_classified().unwrap_err(),
            CaptureFailure::CensusChanged
        );
        let ticket = audio.capture_voices(&[]).unwrap();
        service(&mut s, &c, &mut p, 1, &mut phase);
        assert!(
            matches!(ticket.try_take_classified(), Err(CaptureFailure::Other(_))),
            "unknown queued prefix must not be synthesized"
        );
        let ticket = audio.capture_voices(&[]).unwrap();
        drop(audio);
        assert!(
            ticket.try_take().is_err(),
            "stream retirement cannot leave a ticket pending"
        );
    }
    #[test]
    fn fire_audio_capture_ticket_releases_only_its_own_fifo_reservation() {
        let c = controls();
        let audio = playback(c.clone());
        let mut pool = VoicePool::default();
        let mut service_state = Service::default();
        let mut phase = Duration::ZERO;
        let first = audio.capture_voices(&[]).unwrap();
        assert!(audio.capture_voices(&[]).is_err());
        service(&mut service_state, &c, &mut pool, 0, &mut phase);
        assert!(first.try_take().unwrap().is_some());
        assert!(
            audio.capture_voices(&[]).is_err(),
            "polling bytes alone must retain source lease"
        );
        first.resume();
        let second = audio.capture_voices(&[]).unwrap();
        drop(first);
        assert!(
            audio.capture_voices(&[]).is_err(),
            "dropping consumed older ticket cannot clear new reservation"
        );
        drop(second);
        assert!(audio.capture_voices(&[]).is_ok());
    }
    #[test]
    fn fire_audio_dropped_restore_token_cancels_without_live_publication() {
        let c = controls();
        let audio = playback(c.clone());
        let snapshot = Snapshot {
            stream: 1,
            revision: 1,
            rate: 48000,
            envelope_ns: 0,
            master: 35,
            queued_master: Vec::new(),
            rows: Vec::new(),
        };
        let ticket = audio.stage_voices(snapshot, Vec::new()).unwrap();
        let mut pool = VoicePool::default();
        let mut worker = Service::default();
        let mut phase = Duration::ZERO;
        service(&mut worker, &c, &mut pool, 0, &mut phase);
        let ready = ticket.try_take().unwrap().unwrap();
        assert!(!worker.ready_to_run());
        drop(ready);
        service(&mut worker, &c, &mut pool, 0, &mut phase);
        assert!(worker.ready_to_run());
        assert!(pool.ids().next().is_none());
        assert_eq!(c.frames.load(Ordering::Relaxed), 0);
        assert!(!c.owned.lock().unwrap().staging);
    }
    #[cfg(target_os = "linux")]
    #[test]
    fn fire_audio_null_backend_real_worker_fence_stage_and_fresh_stream() {
        if std::env::var_os("FFXI_FIRE_AUDIO_NULL_TEST").is_none() {
            return;
        }
        // Explicit ALSA null only: exercises actual worker/FFI/FIFO/transaction,
        // and makes no assertion about a physical device's audible frontier.
        fn wait<T>(mut poll: impl FnMut() -> Result<Option<T>, String>) -> T {
            let deadline = std::time::Instant::now() + Duration::from_secs(2);
            loop {
                if let Some(value) = poll().unwrap() {
                    return value;
                }
                assert!(
                    std::time::Instant::now() < deadline,
                    "audio worker did not acknowledge"
                );
                std::thread::sleep(Duration::from_millis(2));
            }
        }
        let source = Playback::checkpointed_effects("null".into()).unwrap();
        source.set_active(true);
        let samples = vec![1000i16; 48000];
        let old = source
            .voice_with_loop(samples.clone(), Some(128), 0.75)
            .unwrap();
        assert!(source.stop_voice(old, 600));
        wait(|| Ok((source.frames_written() > 0).then_some(())));
        // App save deactivates before it requests the fence. Exercise the real
        // run-loop transition, not only the isolated Service state machine.
        source.set_active(false);
        std::thread::sleep(Duration::from_millis(25));
        let inactive_frames = source.frames_written();
        let source_capture = source.capture_voices(&[old]).unwrap();
        let snapshot = wait(|| source_capture.try_take());
        let held_frames = source.frames_written();
        std::thread::sleep(Duration::from_millis(25));
        assert_eq!(
            source.frames_written(),
            held_frames,
            "worker must remain frozen after snapshot polling"
        );
        assert_eq!(held_frames, inactive_frames);
        assert_eq!(snapshot.stream(), source.identity());
        assert_eq!(snapshot.voices().count(), 1);
        let destination = Playback::checkpointed_effects("null".into()).unwrap();
        let ticket = destination
            .stage_voices(
                snapshot,
                vec![RestoreResource {
                    saved: old,
                    samples,
                    loop_start: Some(128),
                }],
            )
            .unwrap();
        let ready = wait(|| ticket.try_take());
        assert_ne!(ready.stream(), source.identity());
        let new = ready.mapping()[0].1;
        assert_eq!(destination.frames_written(), 0);
        assert!(!destination.voice_active(new));
        destination.set_active(true);
        ready.commit();
        wait(|| {
            Ok((destination.frames_written() > 0 && destination.voice_active(new)).then_some(()))
        });
        assert!(!destination.failed());
        source_capture.resume();
        std::thread::sleep(Duration::from_millis(25));
        assert_eq!(
            source.frames_written(),
            held_frames,
            "lease release must keep desired inactive paused"
        );
        source.set_active(true);
        wait(|| Ok((source.frames_written() > held_frames).then_some(())));
    }
    #[test]
    fn fire_audio_pause_failure_keeps_original_stream_and_later_fifo_commands() {
        let c = controls();
        c.active.store(true, Ordering::Release);
        let audio = playback(c.clone());
        let mut pool = VoicePool::default();
        let mut worker = Service::default();
        let mut phase = Duration::from_nanos(200);
        c.owned
            .lock()
            .unwrap()
            .pending
            .push_back(OwnedCommand::Voice(VoiceCommand::Start(
                VoiceId(1),
                vec![100; 200],
                Some(0),
                1.,
            )));
        service(&mut worker, &c, &mut pool, 0, &mut phase);
        let ticket = audio.capture_voices(&[VoiceId(1)]).unwrap();
        assert!(audio.voice_gain(VoiceId(1), 0.5));
        let mut device = FakeQueue {
            delay: 0,
            paused: false,
            fail_pause: true,
        };
        worker
            .received(&c, &mut pool, &mut device, &mut phase, 48000)
            .unwrap();
        assert!(ticket.try_take().is_err());
        assert!(!worker.frozen());
        assert!(!device.paused);
        assert_eq!(pool.sample(0), 50);
        assert!(audio.voice_active(VoiceId(1)));
        assert_eq!(phase, Duration::from_nanos(200));
    }
    #[test]
    fn fire_audio_source_lease_freezes_later_fifo_and_drop_resumes_without_polling() {
        let c = controls();
        c.active.store(true, Ordering::Release);
        let audio = playback(c.clone());
        let mut pool = VoicePool::default();
        let mut worker = Service::default();
        let mut phase = Duration::from_nanos(501);
        let mut device = FakeQueue {
            delay: 0,
            paused: false,
            fail_pause: false,
        };
        c.owned
            .lock()
            .unwrap()
            .pending
            .push_back(OwnedCommand::Voice(VoiceCommand::Start(
                VoiceId(1),
                vec![100; 20],
                Some(0),
                1.,
            )));
        worker
            .received(&c, &mut pool, &mut device, &mut phase, 48000)
            .unwrap();
        let ticket = audio.capture_voices(&[VoiceId(1)]).unwrap();
        assert!(audio.voice_gain(VoiceId(1), 0.5));
        worker
            .received(&c, &mut pool, &mut device, &mut phase, 48000)
            .unwrap();
        assert!(device.paused);
        assert!(worker.frozen());
        assert_eq!(pool.sample(0), 100);
        // The UI never polls this ticket. Its Drop alone must release the worker.
        drop(ticket);
        worker
            .received(&c, &mut pool, &mut device, &mut phase, 48000)
            .unwrap();
        assert!(!device.paused);
        assert!(!worker.frozen());
        assert_eq!(pool.sample(0), 50);
        assert_eq!(phase, Duration::from_nanos(501));
    }
    #[cfg(target_os = "linux")]
    #[test]
    fn fire_audio_run_active_transition_preserves_owned_queue_before_and_after_fence() {
        let mut device = FakeQueue {
            delay: 317,
            paused: false,
            fail_pause: false,
        };
        super::super::update_device_active(&mut device, true, true, false, false).unwrap();
        assert!(device.paused);
        assert_eq!(device.delay, 317);
        super::super::update_device_active(&mut device, true, false, false, true).unwrap();
        assert!(device.paused);
        assert_eq!(device.delay, 317);
        super::super::update_device_active(&mut device, true, false, false, false).unwrap();
        assert!(device.paused);
        assert_eq!(device.delay, 317);
        super::super::update_device_active(&mut device, true, false, true, false).unwrap();
        assert!(!device.paused);
        assert_eq!(device.delay, 317);
        super::super::update_device_active(&mut device, false, true, false, false).unwrap();
        assert_eq!(device.delay, 0, "ordinary stream still clears");
        let mut failed = FakeQueue {
            delay: 91,
            paused: false,
            fail_pause: true,
        };
        assert!(super::super::update_device_active(&mut failed, true, true, false, false).is_err());
        assert_eq!(failed.delay, 91);
        assert!(!failed.paused);
    }
}
