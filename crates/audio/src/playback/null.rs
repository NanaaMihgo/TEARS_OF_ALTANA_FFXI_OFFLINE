//! A software stand-in for ALSA's `null` PCM where ALSA is absent: it
//! accepts frames into a 100 ms queue and drains it at the stream rate in
//! real time while running, so device-paced checks see the same pacing,
//! pause and clear behaviour without a sound card.
use std::time::Instant;

/// The device name that selects this sink.
pub(super) const DEVICE: &str = "null";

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
}

impl Sink {
    pub(super) fn new(_channels: u16, rate: u32) -> Self {
        Self {
            rate,
            capacity: (rate as usize / 10).max(512),
            state: State::Prepared,
            queued: 0,
            since: Instant::now(),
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
        Ok(accepted)
    }
}

#[cfg(test)]
mod tests {
    use super::super::{checkpoint::DeviceQueue, Device};
    use super::*;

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
}
