//! A software stand-in for ALSA's `null` PCM where ALSA is absent: it
//! accepts frames into a 100 ms queue and drains it at the stream rate in
//! real time while running, so device-paced checks see the same pacing,
//! pause and clear behaviour without a sound card.
//!
//! `file:PATH` is the same sink writing what it plays to a file: one file
//! per stream (`PATH.0`, `PATH.1`, ... in the order they open), raw
//! little-endian 16-bit samples, the rate and channels in the log line the
//! stream opens with. A check can then look at what was heard.
use std::time::Instant;

/// The device name that selects this sink.
pub(super) const DEVICE: &str = "null";
/// A device name beginning so selects it with a recording.
pub(super) const FILE: &str = "file:";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum State {
    /// Opened or cleared: frames queue but none play until the first write.
    Prepared,
    Running,
    /// Queued frames are kept and do not drain.
    Paused,
}

pub(super) struct Sink {
    rate: u32,
    capacity: usize,
    state: State,
    /// Frames queued at `since`.
    queued: usize,
    since: Instant,
    record: Option<std::io::BufWriter<std::fs::File>>,
}

impl Sink {
    /// The sink `device` names, or `None` where it names a real device.
    pub(super) fn named(device: &str, channels: u16, rate: u32) -> Option<Result<Self, String>> {
        if device == DEVICE {
            return Some(Ok(Self::new(channels, rate)));
        }
        let path = device.strip_prefix(FILE)?;
        static STREAM: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = STREAM.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        Some(
            std::fs::File::create(format!("{path}.{n}"))
                .map(|file| Self {
                    record: Some(std::io::BufWriter::new(file)),
                    ..Self::new(channels, rate)
                })
                .map_err(|e| format!("{path}.{n}: {e}")),
        )
    }
    pub(super) fn new(_channels: u16, rate: u32) -> Self {
        Self {
            rate,
            capacity: (rate as usize / 10).max(512),
            state: State::Prepared,
            queued: 0,
            since: Instant::now(),
            record: None,
        }
    }
    /// Frames still queued at `now`.
    fn queued_at(&self, now: Instant) -> usize {
        if self.state != State::Running {
            return self.queued;
        }
        let played = now.saturating_duration_since(self.since).as_secs_f64() * f64::from(self.rate);
        self.queued.saturating_sub(played as usize)
    }
    /// Folds the frames played so far into `queued`.
    fn settle(&mut self) {
        let now = Instant::now();
        self.queued = self.queued_at(now);
        self.since = now;
    }
}

impl super::checkpoint::DeviceQueue for Sink {
    fn clear(&mut self) -> Result<(), String> {
        self.queued = 0;
        self.state = State::Prepared;
        self.since = Instant::now();
        Ok(())
    }
    fn delay(&self) -> Result<usize, String> {
        Ok(self.queued_at(Instant::now()))
    }
    fn pause(&mut self, paused: bool) -> Result<(), String> {
        self.settle();
        self.state = match (self.state, paused) {
            (State::Running, true) => State::Paused,
            (State::Paused, false) => State::Running,
            (state, _) => state,
        };
        Ok(())
    }
    fn capacity(&self) -> usize {
        self.capacity
    }
}

impl super::Device for Sink {
    fn write(&mut self, pcm: &[i16], channels: usize) -> Result<usize, String> {
        if self.state == State::Paused {
            return Ok(0);
        }
        self.settle();
        let accepted = (pcm.len() / channels).min(self.capacity - self.queued);
        self.queued += accepted;
        if accepted > 0 {
            self.state = State::Running;
        }
        if let Some(file) = &mut self.record {
            use std::io::Write;
            for sample in &pcm[..accepted * channels] {
                file.write_all(&sample.to_le_bytes())
                    .map_err(|e| e.to_string())?;
            }
        }
        Ok(accepted)
    }
}

#[cfg(test)]
mod tests {
    use super::super::{checkpoint::DeviceQueue, Device};
    use super::*;

    #[test]
    fn a_named_file_records_what_was_accepted() {
        assert!(Sink::named("default", 2, 48000).is_none());
        assert!(Sink::named(DEVICE, 2, 48000).unwrap().is_ok());
        let folder = std::env::temp_dir().join(format!("audio-record-{}", std::process::id()));
        std::fs::create_dir(&folder).unwrap();
        let name = format!("{FILE}{}", folder.join("heard").display());
        let mut sink = Sink::named(&name, 2, 48000).unwrap().unwrap();
        assert_eq!(sink.write(&[1, -2, 3, 4], 2).unwrap(), 2);
        drop(sink);
        let files: Vec<_> = std::fs::read_dir(&folder).unwrap().collect();
        assert_eq!(files.len(), 1);
        let heard = std::fs::read(files[0].as_ref().unwrap().path()).unwrap();
        std::fs::remove_dir_all(&folder).unwrap();
        assert_eq!(heard, [1, 0, 0xfe, 0xff, 3, 0, 4, 0]);
    }
    #[test]
    fn null_sink_bounds_drains_pauses_and_clears() {
        let mut sink = Sink::new(2, 48000);
        assert_eq!(sink.capacity(), 4800);
        assert_eq!(sink.write(&[0; 20000], 2).unwrap(), 4800);
        assert_eq!(sink.write(&[0; 2], 2).unwrap(), 0, "full queue");
        sink.pause(true).unwrap();
        let held = sink.delay().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        assert_eq!(sink.delay().unwrap(), held, "paused queue keeps its frames");
        assert_eq!(sink.write(&[0; 2], 2).unwrap(), 0);
        sink.pause(false).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        assert!(sink.delay().unwrap() < held, "running queue drains");
        sink.clear().unwrap();
        assert_eq!(sink.delay().unwrap(), 0);
        std::thread::sleep(std::time::Duration::from_millis(5));
        assert_eq!(sink.delay().unwrap(), 0);
    }

    /// A one-shot sound reaches the recording at its loudness.
    #[test]
    fn a_recording_holds_a_single_sound() {
        use crate::playback::Playback;
        let path = std::env::temp_dir().join(format!("toa-record-{}", std::process::id()));
        let playback = Playback::switching(format!("file:{}", path.display())).unwrap();
        playback.set_active(true);
        playback.set_volume(50);
        let sample = |n: i16| vec![n; 4800];
        std::thread::sleep(std::time::Duration::from_millis(100));
        assert!(playback.pcm(sample(8000)));
        std::thread::sleep(std::time::Duration::from_millis(400));
        drop(playback);
        let folder = path.parent().unwrap();
        let name = path.file_name().unwrap().to_str().unwrap().to_owned() + ".";
        let mut loudest = 0;
        for file in std::fs::read_dir(folder).unwrap().flatten() {
            if file
                .file_name()
                .to_str()
                .is_some_and(|n| n.starts_with(&name))
            {
                let bytes = std::fs::read(file.path()).unwrap();
                std::fs::remove_file(file.path()).unwrap();
                let samples = bytes
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|b| i16::from_le_bytes([b[0], b[1]]));
                loudest = loudest.max(samples.max().unwrap_or(0));
            }
        }
        assert_eq!(loudest, 4000);
    }
}
