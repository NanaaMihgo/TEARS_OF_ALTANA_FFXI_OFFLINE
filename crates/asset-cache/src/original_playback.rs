//! Original PC controller clocks and blend lifetimes, independently implemented
//! from the owned client observations documented in the v64 provenance report.
//!
//! These are controller primitives, not a routine scheduler or gameplay admission.
//! Callers must resolve resource priority, initial phase and command timing first.
//! The original loader decrements the raw sample count once before controllers
//! see it. Keep that preparation explicit: the final raw sample is an
//! interpolation endpoint, not another playback interval.
use formats::motion::Motion;

type Result<T> = std::result::Result<T, &'static str>;

/// Resolved controller inputs. Delta, blend duration and length override use
/// original controller units; this API deliberately makes no seconds/FPS claim.
#[derive(Clone, Copy, Debug)]
pub struct Playback {
    pub frame: f32,
    pub speed: f32,
    /// The original constructor sign-extends a byte. Zero loops indefinitely;
    /// negative values are already finished, not infinite-repeat sentinels.
    pub loops: i8,
    /// Zero uses raw sample count minus one, after original load preparation.
    /// Only positive overrides are supported here.
    pub length_override: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Clock {
    frame: f32,
    speed: f32,
    loops: i8,
    length: f32,
    rate: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Advance {
    Running,
    Wrapped,
    /// Emitted once, when a positive loop count becomes exhausted.
    Finished,
    AlreadyFinished,
}

impl Clock {
    pub fn new(motion: &Motion, playback: Playback) -> Result<Self> {
        if motion.frame_count < 2
            || motion.frame_count > i16::MAX as u16
            || motion.header_word != 0
            || !motion.timing.is_finite()
            || motion.timing <= 0.
            || !playback.length_override.is_finite()
            || playback.length_override < 0.
            || !playback.speed.is_finite()
        {
            return Err("Invalid original controller source/parameters");
        }
        let length = if playback.length_override > 0. {
            playback.length_override
        } else {
            // Owned resource initializer 0x10018900 decrements +0x34 and
            // marks +0x31 initialized. Motion is the untouched DAT record.
            f32::from(motion.frame_count - 1)
        };
        if !playback.frame.is_finite() || !(0. ..length).contains(&playback.frame) {
            return Err("Original controller initial frame outside period");
        }
        Ok(Self {
            frame: playback.frame,
            speed: playback.speed,
            loops: playback.loops,
            length,
            rate: motion.timing,
        })
    }
    pub fn frame(&self) -> f32 {
        self.frame
    }
    pub fn loops(&self) -> i8 {
        self.loops
    }
    pub fn finished(&self) -> bool {
        self.loops < 0
    }
    pub fn period(&self) -> f32 {
        self.length
    }
    /// Atomic update of the observed 0x10019ab0 clock rules. Large updates
    /// decrement the loop counter once, even if they span several periods.
    pub fn advance(&mut self, delta: f32) -> Result<Advance> {
        nonnegative(delta)?;
        if self.finished() {
            return Ok(Advance::AlreadyFinished);
        }
        // This special source case is update-driven, even for delta/speed zero.
        let next = if self.length == 2. && self.rate == 1. {
            self.frame + 1.
        } else {
            // The native clock stores this intermediate as f32, then evaluates
            // multiply/add in the x87 register. Widen before that last pair to
            // avoid an extra single-precision rounding in the engine.
            let step = (f64::from(self.rate) * 0.5 * f64::from(self.speed)) as f32;
            if !step.is_finite() {
                return Err("Original controller rate overflow");
            }
            (f64::from(self.frame) + f64::from(step) * f64::from(delta)) as f32
        };
        if !next.is_finite() {
            return Err("Original controller frame overflow");
        }
        if next >= 0. && next < self.length {
            self.frame = next;
            return Ok(Advance::Running);
        }
        if self.loops == 1 {
            self.loops = -1;
            self.speed = 0.;
            // Deliberately retain the preceding update's frame, not last key.
            return Ok(Advance::Finished);
        }
        // Bounded remainder avoids native repeated subtraction/addition taking
        // unbounded time on corrupt/extreme input. Integer source periods give
        // the same wrapped frame; no claim of x87 bit identity for overrides.
        let mut frame = f64::from(next) % f64::from(self.length);
        if frame < 0. {
            frame += f64::from(self.length);
        }
        let frame = frame as f32;
        // Rounding up to the endpoint would expose an out-of-period sample.
        if !(0. ..self.length).contains(&frame) {
            return Err("Original controller wrap lost precision");
        }
        self.frame = frame;
        if self.loops > 0 {
            self.loops -= 1;
        }
        Ok(Advance::Wrapped)
    }
}

fn nonnegative(value: f32) -> Result<()> {
    if !value.is_finite() || value < 0. {
        Err("Invalid original controller duration/delta")
    } else {
        Ok(())
    }
}

/// Advance all already-resolved parts against the same delta. Prepare first:
/// one corrupt part must not leave earlier parts a frame ahead of their owner.
pub fn advance_clocks(clocks: &mut [Clock], delta: f32) -> Result<Vec<Advance>> {
    nonnegative(delta)?;
    let mut next = clocks.to_vec();
    let events = next
        .iter_mut()
        .map(|clock| clock.advance(delta))
        .collect::<Result<Vec<_>>>()?;
    clocks.copy_from_slice(&next);
    Ok(events)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BlendState {
    Steady,
    Entering,
    Retiring,
    ChangingAndRetiring,
}

/// Controller weight/lifetime only. This does not blend joints, choose a layer,
/// or interpret an action command's offsets as wall-clock durations.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Blend {
    state: BlendState,
    weight: f32,
    slope: f32,
    change_left: f32,
    life_left: f32,
}
/// Exact controller data. Tags are stable within this independent snapshot
/// schema; no native address or controller pointer is persisted.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BlendSnapshot {
    pub state: u8,
    pub weight: f32,
    pub slope: f32,
    pub change_left: f32,
    pub life_left: f32,
}
impl Blend {
    pub fn snapshot(self) -> BlendSnapshot {
        BlendSnapshot {
            state: match self.state {
                BlendState::Steady => 0,
                BlendState::Entering => 1,
                BlendState::Retiring => 2,
                BlendState::ChangingAndRetiring => 3,
            },
            weight: self.weight,
            slope: self.slope,
            change_left: self.change_left,
            life_left: self.life_left,
        }
    }
    pub fn from_snapshot(s: BlendSnapshot) -> Result<Self> {
        let state = match s.state {
            0 => BlendState::Steady,
            1 => BlendState::Entering,
            2 => BlendState::Retiring,
            3 => BlendState::ChangingAndRetiring,
            _ => return Err("invalid original blend state"),
        };
        if [s.weight, s.slope, s.change_left, s.life_left]
            .into_iter()
            .any(|v| !v.is_finite())
            || s.weight > 1.
        {
            return Err("invalid original blend snapshot");
        }
        Ok(Self {
            state,
            weight: s.weight,
            slope: s.slope,
            change_left: s.change_left,
            life_left: s.life_left,
        })
    }
    pub fn new(duration: f32) -> Result<Self> {
        nonnegative(duration)?;
        // Original constructor replaces zero by one; it is not an instant cut.
        let duration = if duration == 0. { 1. } else { duration };
        let slope = 1. / duration;
        if !slope.is_finite() {
            return Err("Original blend reciprocal overflow");
        }
        Ok(Self {
            state: BlendState::Entering,
            weight: 0.,
            slope,
            change_left: duration,
            life_left: 0.,
        })
    }
    pub fn weight(&self) -> f32 {
        self.weight
    }
    /// The original list constructor forces the oldest of its last three
    /// controllers to full weight without changing that controller's lifetime.
    pub fn make_base(&mut self) {
        self.weight = 1.;
    }
    /// Supersession (0x1001a6f0) keeps the old weight while retiring. If still
    /// entering, it continues the existing slope; it does not start a fade-out.
    pub fn supersede(&mut self, duration: f32) -> Result<()> {
        nonnegative(duration)?;
        match self.state {
            BlendState::Steady => {
                self.state = BlendState::Retiring;
                self.life_left = duration;
            }
            BlendState::Entering => {
                self.state = BlendState::ChangingAndRetiring;
                self.change_left = duration;
                self.life_left = duration;
            }
            BlendState::Retiring | BlendState::ChangingAndRetiring if duration <= 1. => {
                self.state = BlendState::Retiring;
                self.life_left = 0.;
            }
            _ => {}
        }
        Ok(())
    }
    /// Explicit fade request (0x1001a760), used by non-base controller families.
    /// A finished base motion does not automatically receive this request.
    pub fn fade(&mut self, duration: f32) -> Result<()> {
        nonnegative(duration)?;
        if matches!(self.state, BlendState::Steady | BlendState::Entering) {
            let slope = if duration == 0. {
                0.
            } else {
                -self.weight / duration
            };
            if !slope.is_finite() {
                return Err("Original blend fade overflow");
            }
            self.state = BlendState::ChangingAndRetiring;
            self.change_left = duration;
            self.life_left = duration;
            self.slope = slope;
        }
        Ok(())
    }
    /// Returns false when retirement has elapsed. The owner decides whether
    /// the last base controller stays pending an actor callback (0x1001a4b0).
    pub fn advance(&mut self, delta: f32) -> Result<bool> {
        nonnegative(delta)?;
        let mut next = *self;
        let changing = matches!(
            next.state,
            BlendState::Entering | BlendState::ChangingAndRetiring
        );
        let retiring = matches!(
            next.state,
            BlendState::Retiring | BlendState::ChangingAndRetiring
        );
        if changing {
            next.weight =
                (f64::from(next.weight) + f64::from(delta) * f64::from(next.slope)) as f32;
            next.change_left -= delta;
        }
        if retiring {
            next.life_left -= delta;
        }
        if !next.weight.is_finite() || !next.change_left.is_finite() || !next.life_left.is_finite()
        {
            return Err("Original blend update overflow");
        }
        let alive = !retiring || next.life_left > 0.;
        if !alive || (changing && next.change_left <= 0.) {
            next.state = if retiring {
                BlendState::Retiring
            } else {
                BlendState::Steady
            };
        }
        // The expiration return precedes the native lower clamp. Keep that
        // distinction: the last base controller can remain until its owner's
        // callback, and the sampler rejects weights below its threshold.
        next.weight = if alive {
            next.weight.clamp(0., 1.)
        } else {
            next.weight.min(1.)
        };
        *self = next;
        Ok(alive)
    }
}

/// Snapshot taken BEFORE dispatch. Each bit means *any* controller in that
/// base-part list was finished (0x1001a530), not that the list was nonempty or
/// that only its newest controller finished. A blending-out predecessor counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FinishedParts(u8);
impl FinishedParts {
    pub fn capture(parts: [&[Clock]; 3]) -> Self {
        let mut mask = 0;
        for (index, list) in parts.into_iter().enumerate() {
            if list.iter().any(Clock::finished) {
                mask |= 1 << index;
            }
        }
        Self(mask)
    }
    /// Original post-dispatch cleanup (0x100cb8e0). Clear the ENTIRE indicated
    /// list, only when part zero was dispatched, an actor exists and resource
    /// dispatch completed without an unavailable-resource flag.
    pub fn clear_after(self, found: [bool; 3], actor: bool, unavailable: bool) -> [bool; 3] {
        std::array::from_fn(|i| {
            actor && found[0] && !unavailable && !found[i] && self.0 & (1 << i) != 0
        })
    }
}

pub struct Evidence {
    pub sources: String,
    pub clocks: String,
    pub endpoints: String,
    pub motion_count: usize,
    pub update_count: usize,
}

/// Read-only audit over closed body, wardrobe and combat source hashes. Every
/// clock is started independently at zero: this is NOT a routine replay and
/// does not assert resource priority, initial phase handoff or mesh parity.
pub fn audit(root: &std::path::Path) -> std::result::Result<Evidence, String> {
    use crate::{
        original_body,
        rig_probe::{self, SourceFile},
    };
    use std::{collections::BTreeMap, fmt::Write};
    let mut sources = BTreeMap::new();
    for (_, candidate) in original_body::CANDIDATES {
        for source in rig_probe::files(candidate) {
            sources.insert(source.path, *source);
        }
    }
    for manifest in [
        include_str!("original_gear_sources.tsv"),
        include_str!("original_combat_sources.tsv"),
    ] {
        for line in manifest.lines().filter(|line| !line.starts_with('#')) {
            let fields: Vec<_> = line.split('\t').collect();
            if fields.len() != 6 {
                return Err("Invalid closed playback source manifest".into());
            }
            let source = SourceFile {
                path: fields[5],
                sha256: fields[4],
                bytes: fields[3]
                    .parse()
                    .map_err(|_| "Invalid playback source size")?,
            };
            if let Some(old) = sources.insert(source.path, source) {
                if old.bytes != source.bytes || old.sha256 != source.sha256 {
                    return Err("Conflicting playback source identity".into());
                }
            }
        }
    }
    let mut out = Evidence {
        sources: "path\tbytes\tsha256\tmotions\n".into(),
        clocks: "path\trecord\ttag\tcount\trate\tfinished_frame\twrapped_frame\tupdates\n".into(),
        endpoints: "path\trecord\ttag\ttracks\tsigned_rotation_refs\tsigned_translation_refs\tsigned_scale_refs\textra_sample_in_gap\tadjacent_track\tmissing_or_nonfinite\n".into(),
        motion_count: 0, update_count: 0,
    };
    for source in sources.values() {
        let bytes = rig_probe::read_source(root, *source)?;
        let motions = formats::motion::collect(&bytes).map_err(|e| e.to_string())?;
        let records = formats::rom::walk_chunks(&bytes).map_err(|e| e.to_string())?;
        writeln!(
            out.sources,
            "{}\t{}\t{}\t{}",
            source.path,
            source.bytes,
            source.sha256,
            motions.len()
        )
        .unwrap();
        for motion in &motions {
            let playback = Playback {
                frame: 0.,
                speed: 1.,
                loops: 1,
                length_override: 0.,
            };
            let mut finite = Clock::new(motion, playback)?;
            let mut infinite = Clock::new(
                motion,
                Playback {
                    loops: 0,
                    ..playback
                },
            )?;
            // Four updates per stored source frame, then cross the end. For
            // the update-driven two-frame case, preserve its different rule.
            let delta = 0.5 / motion.timing;
            if !delta.is_finite() || delta <= 0. {
                return Err("Unsupported audit clock rate".into());
            }
            let mut finishes = 0;
            let updates = usize::from(motion.frame_count) * 4 + 4;
            for _ in 0..updates {
                if finite.advance(delta)? == Advance::Finished {
                    finishes += 1;
                }
                infinite.advance(delta)?;
                if !(0. ..infinite.period()).contains(&infinite.frame()) {
                    return Err("Playback audit escaped period".into());
                }
            }
            if finishes != 1 || !finite.finished() || infinite.finished() {
                return Err(format!(
                    "Playback lifecycle failed for {} {:?}",
                    source.path, motion.tag
                ));
            }
            writeln!(
                out.clocks,
                "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{updates}",
                source.path,
                motion.record_offset,
                String::from_utf8_lossy(&motion.tag),
                motion.frame_count,
                motion.timing,
                finite.frame(),
                infinite.frame()
            )
            .unwrap();
            out.motion_count += 1;
            out.update_count += updates * 2;

            let record = records
                .iter()
                .find(|r| r.offset == motion.record_offset)
                .ok_or("Missing audit motion record")?;
            let payload = &bytes[record.payload_at()..record.offset + record.region()];
            let table_end = 10 + motion.bones.len() * 84;
            let mut refs = Vec::new();
            let mut signed = [0usize; 3];
            for bone in &motion.bones {
                for (channel, tracks) in [
                    bone.rotation.as_slice(),
                    bone.translation.as_slice(),
                    bone.scale.as_slice(),
                ]
                .into_iter()
                .enumerate()
                {
                    for track in tracks {
                        if track.reference & 0x80000000 != 0 {
                            signed[channel] += 1;
                        }
                        let index = track.reference & 0x7fffffff;
                        if index > 0 {
                            refs.push(10 + index as usize * 4);
                        }
                    }
                }
            }
            refs.sort_unstable();
            refs.dedup();
            let mut counts = [0usize; 3];
            for (index, start) in refs.iter().enumerate() {
                let end = start + usize::from(motion.frame_count) * 4;
                let next = refs.get(index + 1).copied().unwrap_or(payload.len());
                if *start < table_end || end > next {
                    return Err("Overlapping original motion sample arrays".into());
                }
                if end == next && index + 1 < refs.len() {
                    counts[1] += 1;
                } else if end + 4 <= next
                    && payload
                        .get(end..end + 4)
                        .is_some_and(|v| f32::from_le_bytes(v.try_into().unwrap()).is_finite())
                {
                    counts[0] += 1;
                } else {
                    counts[2] += 1;
                }
            }
            writeln!(
                out.endpoints,
                "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                source.path,
                motion.record_offset,
                String::from_utf8_lossy(&motion.tag),
                refs.len(),
                signed[0],
                signed[1],
                signed[2],
                counts[0],
                counts[1],
                counts[2]
            )
            .unwrap();
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn clock(count: u16, rate: f32, frame: f32, speed: f32, loops: i8) -> Clock {
        Clock::new(
            &Motion {
                tag: *b"idl0",
                record_offset: 0,
                header_word: 0,
                frame_count: count + 1,
                timing: rate,
                bones: vec![].into(),
            },
            Playback {
                frame,
                speed,
                loops,
                length_override: 0.,
            },
        )
        .unwrap()
    }
    #[test]
    fn natural_clock_uses_own_rates_and_prepared_period() {
        let mut a = clock(10, 2., 0., 1., 0);
        let mut b = clock(5, 1., 0., 1., 0);
        a.advance(9.5).unwrap();
        b.advance(9.5).unwrap();
        assert_eq!((a.frame(), b.frame()), (9.5, 4.75));
        assert_eq!(a.advance(1.), Ok(Advance::Wrapped));
        assert_eq!(b.advance(1.), Ok(Advance::Wrapped));
        assert_eq!((a.frame(), b.frame()), (0.5, 0.25));
    }
    #[test]
    fn finite_motion_keeps_previous_update_and_finishes_once() {
        let mut c = clock(10, 2., 7.25, 1., 1);
        assert_eq!(c.advance(3.), Ok(Advance::Finished));
        assert_eq!((c.frame(), c.loops()), (7.25, -1));
        assert_eq!(c.advance(100.), Ok(Advance::AlreadyFinished));
        assert_eq!(c.frame(), 7.25);
    }
    #[test]
    fn large_steps_consume_one_loop_and_reverse_wraps() {
        let mut c = clock(10, 2., 3., 1., 3);
        assert_eq!(c.advance(29.), Ok(Advance::Wrapped));
        assert_eq!((c.frame(), c.loops()), (2., 2));
        let mut reverse = clock(10, 2., 1., -1., 2);
        assert_eq!(reverse.advance(3.), Ok(Advance::Wrapped));
        assert_eq!((reverse.frame(), reverse.loops()), (8., 1));
        assert_eq!(reverse.advance(9.), Ok(Advance::Finished));
        assert_eq!(reverse.frame(), 8.);
    }
    #[test]
    fn two_frame_unit_rate_is_update_driven_even_when_paused() {
        let mut c = clock(2, 1., 0., 0., 1);
        assert_eq!(c.advance(0.), Ok(Advance::Running));
        assert_eq!(c.frame(), 1.);
        assert_eq!(c.advance(0.), Ok(Advance::Finished));
        assert_eq!(c.frame(), 1.);
        let mut ordinary = clock(2, 2., 0., 0., 1);
        ordinary.advance(5.).unwrap();
        assert_eq!(ordinary.frame(), 0.);
    }
    #[test]
    fn invalid_clock_updates_are_atomic() {
        let mut c = clock(10, f32::MAX, 2., f32::MAX, 2);
        for delta in [-1., f32::NAN, f32::INFINITY, f32::MAX] {
            let old = c;
            assert!(c.advance(delta).is_err());
            assert_eq!(c, old);
        }
        let mut negative = clock(10, 2., 4., 1., -128);
        assert_eq!(negative.advance(1.), Ok(Advance::AlreadyFinished));
    }
    #[test]
    fn a_bad_later_part_does_not_advance_the_earlier_part() {
        let mut parts = [
            clock(10, 2., 1., 1., 0),
            clock(10, f32::MAX, 0., f32::MAX, 0),
        ];
        let before = parts;
        assert!(advance_clocks(&mut parts, 1.).is_err());
        assert_eq!(parts, before);
        parts[1] = clock(10, 4., 0., 1., 0);
        assert_eq!(
            advance_clocks(&mut parts, 1.).unwrap(),
            [Advance::Running; 2]
        );
        assert_eq!((parts[0].frame(), parts[1].frame()), (2., 2.));
    }
    #[test]
    fn source_bounds_and_override_are_validated_before_admission() {
        let mut m = Motion {
            tag: *b"idl0",
            record_offset: 0,
            header_word: 0,
            frame_count: 10,
            timing: 2.,
            bones: vec![].into(),
        };
        let p = Playback {
            frame: 3.,
            speed: 1.,
            loops: 0,
            length_override: 4.,
        };
        let mut c = Clock::new(&m, p).unwrap();
        assert_eq!(c.advance(2.), Ok(Advance::Wrapped));
        assert_eq!(c.frame(), 1.);
        for count in [0, 32768, u16::MAX] {
            m.frame_count = count;
            assert!(Clock::new(&m, p).is_err());
        }
        m.frame_count = 10;
        m.header_word = 0x100;
        assert!(Clock::new(&m, p).is_err());
        m.header_word = 0;
        for rate in [0., -1., f32::INFINITY, f32::NAN] {
            m.timing = rate;
            assert!(Clock::new(&m, p).is_err());
        }
        m.timing = 2.;
        for frame in [-1., 4., f32::NAN] {
            assert!(Clock::new(&m, Playback { frame, ..p }).is_err());
        }
        for length_override in [-1., f32::INFINITY, f32::NAN] {
            assert!(Clock::new(
                &m,
                Playback {
                    length_override,
                    ..p
                }
            )
            .is_err());
        }
    }
    #[test]
    fn entering_supersession_keeps_slope_and_expiry() {
        let mut b = Blend::new(8.).unwrap();
        b.advance(2.).unwrap();
        assert_eq!(b.weight(), 0.25);
        b.supersede(3.).unwrap();
        assert_eq!(b.advance(2.), Ok(true));
        assert_eq!(b.weight(), 0.5);
        assert_eq!(b.advance(1.), Ok(false));
        assert_eq!(b.weight(), 0.625);
    }
    #[test]
    fn steady_retirement_is_not_a_fade() {
        let mut b = Blend::new(0.).unwrap();
        b.advance(1.).unwrap();
        assert_eq!(b.weight(), 1.);
        b.supersede(4.).unwrap();
        assert_eq!(b.advance(2.), Ok(true));
        assert_eq!(b.weight(), 1.);
        b.supersede(9.).unwrap(); // already retiring: cannot extend lifetime
        assert_eq!(b.advance(2.), Ok(false));
        assert_eq!(b.weight(), 1.);
    }
    #[test]
    fn explicit_fade_and_repeated_short_retirement() {
        let mut b = Blend::new(2.).unwrap();
        b.advance(1.).unwrap();
        b.fade(4.).unwrap();
        b.advance(2.).unwrap();
        assert_eq!(b.weight(), 0.25);
        assert_eq!(b.advance(2.), Ok(false));
        assert_eq!(b.weight(), 0.);
        let mut b = Blend::new(8.).unwrap();
        b.supersede(10.).unwrap();
        b.supersede(1.).unwrap();
        assert_eq!(b.advance(0.), Ok(false));
        let mut b = Blend::new(1.).unwrap();
        b.advance(1.).unwrap();
        b.fade(1.).unwrap();
        assert_eq!(b.advance(2.), Ok(false));
        assert_eq!(b.weight(), -1.);
    }
    #[test]
    fn base_weight_and_invalid_blend_inputs_preserve_lifetime() {
        let mut b = Blend::new(4.).unwrap();
        b.make_base();
        b.advance(1.).unwrap();
        assert_eq!(b.weight(), 1.);
        for value in [-1., f32::NAN, f32::INFINITY] {
            let old = b;
            assert!(b.advance(value).is_err());
            assert_eq!(b, old);
            assert!(b.fade(value).is_err());
            assert_eq!(b, old);
            assert!(b.supersede(value).is_err());
            assert_eq!(b, old);
        }
    }
    #[test]
    fn cleanup_counts_finished_predecessors_and_requires_successful_part_zero() {
        let running = clock(10, 1., 0., 1., 0);
        let finished = clock(10, 1., 0., 1., -1);
        let parts = FinishedParts::capture([&[], &[running], &[finished, running]]);
        assert_eq!(
            parts.clear_after([true, false, false], true, false),
            [false, false, true]
        );
        assert_eq!(
            parts.clear_after([true, false, true], true, false),
            [false; 3]
        );
        for (found, actor, unavailable) in [
            ([false; 3], true, false),
            ([true, false, false], false, false),
            ([true, false, false], true, true),
        ] {
            assert_eq!(parts.clear_after(found, actor, unavailable), [false; 3]);
        }
    }
}
