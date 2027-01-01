//! Event effect files: the named type-7 schedulers the event scripts start
//! (camera shots `sNNN`/`vNNN`, screen fades `fdo1`/`fdi1`/`ovl1`) and the
//! type-6 camera path chunks the shots run.
//!
//! An event effect file is a flat list of 16-byte-headed records from
//! offset 0 (an `evte` group record first, `end\0` last). A scheduler's main
//! command list (its second section) holds commands of
//! `[u32 op | words << 8][u32 delay | duration << 16][args…]`; the delay is
//! the wait after the command runs.
//!
//! Camera path payload (after the record header): 16 runtime bytes, u32
//! word (low byte key count, bit 19 prepend / bit 20 append the current
//! camera, second byte smoothing), u32 time easing (0..=4 or a curve name),
//! 8 runtime bytes, then 48-byte keys: eye xyz, lens, target xyz, roll, key
//! time on 0..1, 12 padding bytes. Engine Y points down.
use crate::effect::parse_type7_program;
use crate::{io, rom, FormatError, FormatResult};

/// Largest accepted effect file.
pub const MAX_FILE: usize = 4 * 1024 * 1024;
const MAX_KEYS: usize = 64;

/// One top-level record of an effect file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Record {
    pub offset: usize,
    pub name: [u8; 4],
    /// Record type (low 7 bits of the declared word).
    pub kind: u8,
    /// Total size including the 16-byte header.
    pub size: usize,
}

/// Walk the records of an effect file.
pub fn records(bytes: &[u8]) -> FormatResult<Vec<Record>> {
    let invalid = FormatError::InvalidEvent;
    if bytes.len() > MAX_FILE {
        return Err(invalid("effect file larger than the accepted bound"));
    }
    let mut out = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        let declared = io::u32_at(bytes, at + 4)?;
        let size = rom::declared_region(declared);
        if size < rom::RECORD_HEADER_SIZE || at + size > bytes.len() {
            return Err(invalid("effect record size"));
        }
        out.push(Record {
            offset: at,
            name: bytes[at..at + 4].try_into().unwrap(),
            kind: (declared & 0x7F) as u8,
            size,
        });
        at += size;
    }
    Ok(out)
}

/// What a scheduler command does, for the forms event shots and fades use.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// 0x04: run the named camera path for the command's duration.
    Camera([u8; 4]),
    /// 0x0F: run the factor the finished scene picture is multiplied by to
    /// the colour word (0xAABBGGRR, 0x80 = 1.0, the alpha unused) over the
    /// duration.
    Fade(u32),
    /// 0x10: the overlay form of `ovl1` (meaning unknown).
    Overlay,
    /// 0x00/0x01 bookkeeping and any other command (kept for timing).
    Other(u8),
}

/// One scheduler command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Command {
    pub action: Action,
    /// Ticks until the next command runs.
    pub delay: u16,
    /// The command's own duration in ticks.
    pub duration: u16,
}

/// A named scheduler's main command list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Schedule {
    pub name: [u8; 4],
    pub commands: Vec<Command>,
    /// The nominal total length in ticks (payload +0x1C).
    pub nominal: u32,
}

impl Schedule {
    /// Ticks until every command has run (the sum of the delays) and
    /// finished its own duration.
    pub fn length(&self) -> u32 {
        let mut at = 0u32;
        let mut end = 0u32;
        for c in &self.commands {
            end = end.max(at + c.duration as u32);
            at += c.delay as u32;
        }
        end.max(at)
    }

    /// Start tick of each command.
    pub fn starts(&self) -> Vec<u32> {
        let mut at = 0u32;
        self.commands
            .iter()
            .map(|c| {
                let start = at;
                at += c.delay as u32;
                start
            })
            .collect()
    }
}

/// Parse a type-7 scheduler record payload (after the 16-byte header).
pub fn parse_schedule(name: [u8; 4], payload: &[u8]) -> FormatResult<Schedule> {
    let program = parse_type7_program(payload)?;
    let nominal = io::u32_at(payload, 0x1C)?;
    let mut commands = Vec::new();
    for c in &program.sections[1].commands {
        let op = c.header as u8;
        if op == 0 {
            break;
        }
        let timing = if c.data.len() >= 4 {
            u32::from_le_bytes(c.data[..4].try_into().unwrap())
        } else {
            0
        };
        let action = match op {
            0x04 if c.data.len() >= 8 => Action::Camera(c.data[4..8].try_into().unwrap()),
            0x0F if c.data.len() >= 8 => {
                Action::Fade(u32::from_le_bytes(c.data[4..8].try_into().unwrap()))
            }
            0x10 => Action::Overlay,
            other => Action::Other(other),
        };
        commands.push(Command {
            action,
            delay: timing as u16,
            duration: (timing >> 16) as u16,
        });
    }
    Ok(Schedule {
        name,
        commands,
        nominal,
    })
}

/// Time easing of a camera path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Easing {
    Linear,
    /// sin(πt/2).
    EaseOut,
    /// 1 − cos(πt/2).
    EaseIn,
    /// Piecewise-sine ease-in-out.
    InOut,
    /// 0.5 − 0.5·cos(πt).
    Smooth,
    /// A named curve record (type 0x19) used as the time remap.
    Curve([u8; 4]),
}

impl Easing {
    pub fn from_word(word: u32) -> Self {
        match word {
            0 => Self::Linear,
            1 => Self::EaseOut,
            2 => Self::EaseIn,
            3 => Self::InOut,
            4 => Self::Smooth,
            other => Self::Curve(other.to_le_bytes()),
        }
    }

    /// Remap normalised time. Curve remaps are not decoded here; they fall
    /// back to the smooth step.
    pub fn apply(self, t: f32) -> f32 {
        use std::f32::consts::{FRAC_PI_2, PI};
        let t = t.clamp(0.0, 1.0);
        match self {
            Self::Linear => t,
            Self::EaseOut => (FRAC_PI_2 * t).sin(),
            Self::EaseIn => 1.0 - (FRAC_PI_2 * t).cos(),
            Self::InOut => {
                if t < 0.5 {
                    0.5 * (1.0 - (PI * t).cos())
                } else {
                    0.5 + 0.5 * (PI * (t - 0.5)).sin()
                }
            }
            Self::Smooth | Self::Curve(_) => 0.5 - 0.5 * (PI * t).cos(),
        }
    }
}

/// One camera key (engine space; Y points down).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Key {
    pub eye: [f32; 3],
    pub lens: f32,
    pub target: [f32; 3],
    pub roll: f32,
    pub time: f32,
}

/// A sampled camera.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sample {
    pub eye: [f32; 3],
    pub target: [f32; 3],
    pub lens: f32,
    pub roll: f32,
}

/// A type-6 camera path.
#[derive(Debug, Clone, PartialEq)]
pub struct Path {
    pub keys: Vec<Key>,
    pub prepend_current: bool,
    pub append_current: bool,
    /// Per-frame blend factor toward the sampled camera, /255 (0 = none).
    pub smoothing: u8,
    pub easing: Easing,
}

/// Parse a type-6 camera path payload (after the 16-byte header).
pub fn parse_path(payload: &[u8]) -> FormatResult<Path> {
    let invalid = FormatError::InvalidEvent;
    let word = io::u32_at(payload, 0x10)?;
    let easing = Easing::from_word(io::u32_at(payload, 0x14)?);
    let count = (word & 0xFF) as usize;
    if count == 0 || count > MAX_KEYS {
        return Err(invalid("camera path key count"));
    }
    let mut keys = Vec::with_capacity(count);
    for k in 0..count {
        let at = 0x20 + k * 48;
        let f = |i: usize| io::f32_at(payload, at + i * 4);
        let key = Key {
            eye: [f(0)?, f(1)?, f(2)?],
            lens: f(3)?,
            target: [f(4)?, f(5)?, f(6)?],
            roll: f(7)?,
            time: f(8)?,
        };
        if !key.eye.iter().chain(&key.target).all(|v| v.is_finite())
            || !key.time.is_finite()
            || !key.lens.is_finite()
        {
            return Err(invalid("camera key value"));
        }
        keys.push(key);
    }
    if keys.windows(2).any(|w| w[1].time < w[0].time) {
        return Err(invalid("camera key times out of order"));
    }
    Ok(Path {
        keys,
        prepend_current: word & (1 << 19) != 0,
        append_current: word & (1 << 20) != 0,
        smoothing: (word >> 8) as u8,
        easing,
    })
}

fn catmull(p0: f32, p1: f32, p2: f32, p3: f32, s: f32) -> f32 {
    let s2 = s * s;
    let s3 = s2 * s;
    0.5 * ((2.0 * p1)
        + (-p0 + p2) * s
        + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * s2
        + (-p0 + 3.0 * p1 - 3.0 * p2 + p3) * s3)
}

impl Path {
    /// The keys with the current camera prepended/appended as the flags ask
    /// (at times 0 and 1).
    pub fn effective_keys(&self, current: Option<Sample>) -> Vec<Key> {
        let mut keys = self.keys.clone();
        if let Some(c) = current {
            let key = |time| Key {
                eye: c.eye,
                lens: c.lens,
                target: c.target,
                roll: c.roll,
                time,
            };
            if self.prepend_current {
                keys.insert(0, key(0.0));
            }
            if self.append_current {
                keys.push(key(1.0));
            }
        }
        keys
    }

    /// Sample at normalised command time `t` (0..1, before easing). The
    /// keys are interpolated by a Catmull-Rom spline over the key times
    /// (the client's exact cubic basis is not known).
    pub fn sample(&self, t: f32, current: Option<Sample>) -> Sample {
        let keys = self.effective_keys(current);
        let u = self.easing.apply(t);
        let last = keys.len() - 1;
        let mut i = 0;
        while i < last && keys[i + 1].time <= u {
            i += 1;
        }
        if i >= last {
            let k = keys[last];
            return Sample {
                eye: k.eye,
                target: k.target,
                lens: k.lens,
                roll: k.roll,
            };
        }
        let (t0, t1) = (keys[i].time, keys[i + 1].time);
        let s = if t1 > t0 {
            ((u - t0) / (t1 - t0)).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let k0 = keys[i.saturating_sub(1)];
        let k1 = keys[i];
        let k2 = keys[i + 1];
        let k3 = keys[(i + 2).min(last)];
        let v3 = |f: fn(&Key) -> [f32; 3]| {
            let (a, b, c, d) = (f(&k0), f(&k1), f(&k2), f(&k3));
            [0, 1, 2].map(|j| catmull(a[j], b[j], c[j], d[j], s))
        };
        Sample {
            eye: v3(|k| k.eye),
            target: v3(|k| k.target),
            lens: catmull(k0.lens, k1.lens, k2.lens, k3.lens, s),
            roll: catmull(k0.roll, k1.roll, k2.roll, k3.roll, s),
        }
    }
}

/// Everything event playback needs from one effect file.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct EffectFile {
    pub schedules: Vec<Schedule>,
    pub paths: Vec<([u8; 4], Path)>,
}

impl EffectFile {
    /// Parse the schedulers and camera paths of an effect file. Records of
    /// other kinds are skipped; schedulers or paths that fail to parse are
    /// errors.
    pub fn parse(bytes: &[u8]) -> FormatResult<Self> {
        let mut out = Self::default();
        for r in records(bytes)? {
            let payload = &bytes[r.offset + rom::RECORD_HEADER_SIZE..r.offset + r.size];
            match r.kind {
                7 => out.schedules.push(parse_schedule(r.name, payload)?),
                6 => out.paths.push((r.name, parse_path(payload)?)),
                _ => {}
            }
        }
        Ok(out)
    }

    pub fn schedule(&self, name: [u8; 4]) -> Option<&Schedule> {
        self.schedules.iter().find(|s| s.name == name)
    }

    pub fn path(&self, name: [u8; 4]) -> Option<&Path> {
        self.paths.iter().find(|(n, _)| *n == name).map(|(_, p)| p)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(eye: [f32; 3], target: [f32; 3], time: f32) -> Key {
        Key {
            eye,
            lens: 500.0,
            target,
            roll: 0.0,
            time,
        }
    }

    #[test]
    fn samples_two_and_three_key_paths() {
        let path = Path {
            keys: vec![
                key([0.0, 0.0, 0.0], [0.0, 0.0, 10.0], 0.0),
                key([10.0, 0.0, 0.0], [10.0, 0.0, 10.0], 1.0),
            ],
            prepend_current: false,
            append_current: false,
            smoothing: 0,
            easing: Easing::Linear,
        };
        assert!((path.sample(0.5, None).eye[0] - 5.0).abs() < 1e-4);
        assert_eq!(path.sample(1.0, None).eye, [10.0, 0.0, 0.0]);
        assert_eq!(path.sample(0.0, None).eye, [0.0, 0.0, 0.0]);
        let mut three = path.clone();
        three.keys.insert(1, key([2.0, 0.0, 0.0], [0.0; 3], 0.5));
        assert!((three.sample(0.5, None).eye[0] - 2.0).abs() < 1e-4);
        let smooth = Path {
            easing: Easing::Smooth,
            ..path.clone()
        };
        assert!(smooth.sample(0.25, None).eye[0] < 2.5);
        let mut prepend = path;
        prepend.prepend_current = true;
        let cur = Sample {
            eye: [-10.0, 0.0, 0.0],
            target: [0.0; 3],
            lens: 400.0,
            roll: 0.0,
        };
        assert_eq!(prepend.effective_keys(Some(cur)).len(), 3);
        assert_eq!(prepend.sample(0.0, Some(cur)).eye, [0.0, 0.0, 0.0]);
    }

    #[test]
    fn easing_ends_are_fixed() {
        for e in [
            Easing::Linear,
            Easing::EaseOut,
            Easing::EaseIn,
            Easing::InOut,
            Easing::Smooth,
        ] {
            assert!(e.apply(0.0).abs() < 1e-6);
            assert!((e.apply(1.0) - 1.0).abs() < 1e-6);
            assert!((e.apply(0.5) - 0.5).abs() < 0.3);
        }
    }

    #[test]
    fn walks_records_and_parses_paths() {
        let mut bytes = Vec::new();
        let header = |name: &[u8; 4], kind: u32, size: usize| {
            let mut h = name.to_vec();
            h.extend((((size as u32) << 3) | kind).to_le_bytes());
            h.extend([0u8; 8]);
            h
        };
        bytes.extend(header(b"evte", 1, 32));
        bytes.extend([0u8; 16]);
        let mut payload = vec![0u8; 0x20 + 2 * 48];
        payload[0x10] = 2;
        for (k, x) in [(0usize, 1.0f32), (1, 3.0)] {
            let at = 0x20 + k * 48;
            payload[at..at + 4].copy_from_slice(&x.to_le_bytes());
            payload[at + 12..at + 16].copy_from_slice(&500f32.to_le_bytes());
            payload[at + 32..at + 36].copy_from_slice(&(k as f32).to_le_bytes());
        }
        let size = 16 + payload.len();
        let size16 = size.div_ceil(16) * 16;
        payload.resize(size16 - 16, 0);
        bytes.extend(header(b"c043", 6, size16));
        bytes.extend(&payload);
        bytes.extend(header(b"end\0", 0, 16));
        let file = EffectFile::parse(&bytes).unwrap();
        let p = file.path(*b"c043").unwrap();
        assert_eq!(p.keys.len(), 2);
        assert!((p.sample(0.5, None).eye[0] - 2.0).abs() < 1e-4);
        assert!(records(&bytes[..40]).is_err());
    }
}
