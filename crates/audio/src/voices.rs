//! Owned positive voice identities and count-based stop envelopes. Native Q12
//! volume control is mapped linearly to PCM here; its native loudness table is
//! not reconstructed. The 16ms envelope clock is independent of PCM periods.
use std::collections::BTreeMap;
pub mod checkpoint;
// Native volume-table entries, retained in Q12 controller units.
const FULL_CONTROL: i64 = 4096 << 12;
const STOP_CONTROL: i64 = 2340 << 12;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct VoiceId(pub(crate) u32);
impl VoiceId {
    pub fn value(self) -> u32 {
        self.0
    }
    pub fn from_value(value: u32) -> Result<Self, String> {
        if value == 0 || value > 0x7fff_ffff {
            Err("invalid owned voice ID".into())
        } else {
            Ok(Self(value))
        }
    }
}
#[derive(Debug)]
pub(crate) enum Command {
    Start(VoiceId, Vec<i16>, Option<usize>, f32),
    Stop(VoiceId, u32),
    Gain(VoiceId, f32),
    /// Left (-1) to right (1).
    Pan(VoiceId, f32),
}
struct Voice {
    samples: Vec<i16>,
    frame: usize,
    loop_start: Option<usize>,
    gain: f32,
    /// Left (-1) to right (1); not part of a checkpoint.
    pan: f32,
    volume: i64,
    envelope: Option<(u32, i64)>,
    identity: Option<checkpoint::PcmIdentity>,
}
impl Voice {
    /// Intro plays once; subsequent reads wrap only the declared source span.
    /// Subtraction before addition also bounds arbitrarily large refill offsets.
    fn index_after(&self, offset: usize) -> Option<usize> {
        let remaining = self.samples.len() - self.frame;
        if offset < remaining {
            Some(self.frame + offset)
        } else {
            self.loop_start
                .map(|start| start + (offset - remaining) % (self.samples.len() - start))
        }
    }
}
#[derive(Default)]
pub(crate) struct Pool {
    voices: BTreeMap<VoiceId, Voice>,
}
impl Pool {
    pub fn command(&mut self, command: Command) {
        match command {
            Command::Start(id, samples, loop_start, gain) => {
                if self.voices.len() < 64
                    && !samples.is_empty()
                    && loop_start.is_none_or(|start| start < samples.len())
                {
                    self.voices.insert(
                        id,
                        Voice {
                            samples,
                            frame: 0,
                            loop_start,
                            gain,
                            pan: 0.,
                            volume: FULL_CONTROL,
                            envelope: None,
                            identity: None,
                        },
                    );
                }
            }
            Command::Stop(id, duration) => {
                if let Some(voice) = self.voices.get_mut(&id) {
                    let n = (u64::from(duration) * 50 / 60).min(u64::from(u32::MAX)) as u32;
                    if n == 0 {
                        voice.volume = 0;
                        voice.envelope = Some((1, 0));
                    } else {
                        voice.envelope =
                            Some((n, (STOP_CONTROL - voice.volume + 2048) / i64::from(n)));
                    }
                }
            }
            Command::Gain(id, gain) => {
                if let Some(voice) = self.voices.get_mut(&id) {
                    voice.gain = gain;
                }
            }
            Command::Pan(id, pan) => {
                if let Some(voice) = self.voices.get_mut(&id) {
                    voice.pan = pan;
                }
            }
        }
    }
    pub fn tick(&mut self) {
        self.voices.retain(|_, v| {
            if let Some((remaining, step)) = &mut v.envelope {
                *remaining -= 1;
                v.volume += *step;
                return *remaining > 0;
            }
            true
        });
    }
    #[cfg(test)]
    pub fn sample(&self, offset: usize) -> i64 {
        self.sample_on(offset, None)
    }
    /// The mix for one side of a stereo stream (`Some(true)`: the right
    /// one), or for a stream without sides. ENGINE: a voice to one side is
    /// lowered on the other in proportion, and not raised on its own.
    pub fn sample_on(&self, offset: usize, right: Option<bool>) -> i64 {
        self.voices
            .values()
            .map(|v| {
                let sample = f64::from(v.index_after(offset).map_or(0, |i| v.samples[i]));
                let side = match right {
                    Some(true) => 1. + v.pan.min(0.),
                    Some(false) => 1. - v.pan.max(0.),
                    None => 1.,
                };
                (sample * f64::from(v.gain) * f64::from(side) * v.volume.max(0) as f64
                    / FULL_CONTROL as f64) as i64
            })
            .sum()
    }
    pub fn advance(&mut self, frames: usize) {
        self.voices.retain(|_, v| {
            if let Some(frame) = v.index_after(frames) {
                v.frame = frame;
                true
            } else {
                false
            }
        });
    }
    pub fn ids(&self) -> impl Iterator<Item = VoiceId> + '_ {
        self.voices.keys().copied()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn start(pool: &mut Pool, id: u32) {
        pool.command(Command::Start(VoiceId(id), vec![1000; 48000], None, 1.));
    }
    #[test]
    fn owned_voice_identity_fifo_and_exact_fade_passes() {
        let mut p = Pool::default();
        start(&mut p, 1);
        start(&mut p, 2);
        p.command(Command::Stop(VoiceId(1), 30));
        assert_eq!(
            p.sample(0),
            2000,
            "stop consumption doesn't recursively step envelope"
        );
        for _ in 0..24 {
            p.tick();
        }
        assert_eq!(p.ids().collect::<Vec<_>>(), [VoiceId(1), VoiceId(2)]);
        assert_eq!(
            p.voices[&VoiceId(1)].volume,
            9_874_312,
            "native signed truncation rounding has no final snap"
        );
        assert_eq!(p.voices[&VoiceId(1)].envelope, Some((1, -287_621)));
        p.tick();
        assert_eq!(p.ids().collect::<Vec<_>>(), [VoiceId(2)]);
        p.command(Command::Stop(VoiceId(999), 30));
        assert_eq!(p.sample(0), 1000);
    }
    #[test]
    fn a_voice_to_one_side_is_lowered_on_the_other() {
        let mut p = Pool::default();
        start(&mut p, 1);
        let sides = |p: &Pool| [Some(false), Some(true), None].map(|s| p.sample_on(0, s));
        assert_eq!(sides(&p), [1000; 3]);
        p.command(Command::Pan(VoiceId(1), 0.75));
        assert_eq!(sides(&p), [250, 1000, 1000]);
        p.command(Command::Pan(VoiceId(1), -1.));
        assert_eq!(sides(&p), [1000, 0, 1000]);
    }
    #[test]
    fn owned_voice_zero_short_fades_and_failed_start_are_scoped() {
        for duration in [0, 1] {
            let mut p = Pool::default();
            start(&mut p, 1);
            p.command(Command::Stop(VoiceId(1), duration));
            assert_eq!(p.sample(0), 0);
            assert_eq!(p.ids().count(), 1);
            p.tick();
            assert_eq!(p.ids().count(), 0);
        }
        let mut p = Pool::default();
        p.command(Command::Start(VoiceId(1), Vec::new(), None, 1.));
        start(&mut p, 2);
        p.command(Command::Stop(VoiceId(1), 30));
        assert_eq!(p.ids().collect::<Vec<_>>(), [VoiceId(2)]);
    }
    #[test]
    fn owned_voice_finished_census_and_position_gain_do_not_restart() {
        let mut p = Pool::default();
        start(&mut p, 1);
        p.advance(10);
        p.command(Command::Gain(VoiceId(1), 0.5));
        assert_eq!(p.sample(0), 500);
        assert_eq!(p.voices[&VoiceId(1)].frame, 10);
        p.advance(48000);
        assert_eq!(p.ids().count(), 0);
    }
    #[test]
    fn owned_voice_loop_refills_keep_intro_once_and_partial_write_position() {
        let mut p = Pool::default();
        p.command(Command::Start(
            VoiceId(1),
            vec![10, 20, 30, 40, 50],
            Some(2),
            1.,
        ));
        let first: Vec<_> = (0..14).map(|i| p.sample(i)).collect();
        assert_eq!(
            first,
            [10, 20, 30, 40, 50, 30, 40, 50, 30, 40, 50, 30, 40, 50]
        );
        p.advance(4);
        assert_eq!((0..10).map(|i| p.sample(i)).collect::<Vec<_>>(), first[4..]);
        p.advance(1);
        assert_eq!(p.voices[&VoiceId(1)].frame, 2);
        p.advance(3 * 1000 + 2);
        assert_eq!(p.sample(0), 50);
        assert!(p.voices[&VoiceId(1)].index_after(usize::MAX).unwrap() < 5);
        p.command(Command::Start(VoiceId(2), vec![1], Some(1), 1.));
        assert_eq!(p.ids().count(), 1, "invalid empty loop refused");
    }
    #[test]
    fn owned_voice_horutoto_spans_survive_eof_and_stop_only_selected_owner() {
        let mut p = Pool::default();
        for (id, count, start) in [(1, 297376, 97024), (2, 384000, 168016)] {
            let mut samples = vec![1000; count];
            samples[0] = 100;
            samples[start] = 200;
            p.command(Command::Start(VoiceId(id), samples, Some(start), 1.));
        }
        p.command(Command::Start(VoiceId(3), vec![1000; 68352], None, 1.));
        p.advance(48000 * 9);
        assert_eq!(p.ids().collect::<Vec<_>>(), [VoiceId(1), VoiceId(2)]);
        assert_eq!(p.voices[&VoiceId(1)].frame, 231648);
        assert_eq!(p.voices[&VoiceId(2)].frame, 216016);
        p.command(Command::Stop(VoiceId(2), 300));
        for _ in 0..249 {
            p.tick();
            p.advance(768);
        }
        assert_eq!(p.ids().count(), 2, "loop keeps playing during its fade");
        p.tick();
        assert_eq!(p.ids().collect::<Vec<_>>(), [VoiceId(1)]);
        p.command(Command::Stop(VoiceId(1), 0));
        assert_eq!(p.sample(0), 0);
        p.tick();
        assert_eq!(p.ids().count(), 0);
    }
}
