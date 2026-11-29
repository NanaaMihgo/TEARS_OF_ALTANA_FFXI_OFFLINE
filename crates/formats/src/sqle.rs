//! `SQLE` objects used by the character-creation preview ("dancer") and the
//! delta-compressed `PlaybackChannel` performance tracks.
//!
//! Every dancer object (motion channel, TriStrip shape, skeleton, skin)
//! starts with a 0x60-byte header: magic `SQLE`, a flags word (bit 0 = the
//! object is byte-swapped; never set in owned data and rejected here), the
//! object type, the version, then an 80-byte ASCII comment block that
//! starts with a newline and is NUL-terminated (bytes after the NUL are
//! junk). The comment is informational only, e.g.
//! `MOTION: PBChannel v.3, time=79.5333, size=16, frames=2387, step=1e-05`.
//!
//! ## PlaybackChannel (type 0x50003, version 3)
//!
//! Payload at 0x60: `f32 timeSpan`, `i32 channelCount`, `i32 frameCount`,
//! `f32 tolerance` (encoder only), `i32 compressed`, then channel data and
//! finally `channelCount × i32` data types. The object ends exactly after
//! the data-type array.
//!
//! * Raw form: `channelCount × frameCount` floats, frame-major.
//! * Compressed form: per channel `i32 byteCount`, `i32 bits` (0/2/4/8/16),
//!   `f32 quantStep`, `f32 initialValue`, then `byteCount` bytes holding
//!   `frameCount − 1` sign-magnitude delta codes packed most-significant
//!   bit first (so 16-bit codes are big-endian). `value(f) = initial +
//!   quantStep × Σ codes[0..f]`. Width 0 means a constant channel whose
//!   single data byte is ignored.
//!
//! Data types: 0 and 2 are linear scalars; 1 marks four consecutive
//! channels that form an `(x, y, z, w)` quaternion, interpolated by slerp.
//! Time maps to frames as `t × (frameCount − 1) / timeSpan`, clamped to the
//! last frame.

use crate::error::{FormatError, FormatResult};

/// Object magic.
pub const MAGIC: &[u8; 4] = b"SQLE";
/// Size of the common object header; payloads start here.
pub const HEADER_SIZE: usize = 0x60;
/// Version bit that skeleton and skin objects must carry ("binary").
pub const BINARY_VERSION_FLAG: u32 = 0x1_0000;

/// Object type words.
pub mod object_type {
    pub const FRAME_CHANNEL: u32 = 0x0005_0001;
    pub const KEY_CHANNEL: u32 = 0x0005_0002;
    pub const PLAYBACK_CHANNEL: u32 = 0x0005_0003;
    pub const TRISTRIP: u32 = 0x000A_0009;
    pub const CURVES: u32 = 0x000A_0002;
    pub const POINTS: u32 = 0x000A_0005;
    pub const SKELETON: u32 = 0x000B_0001;
    pub const SKIN: u32 = 0x0015_0001;
}

/// Upper bound on decoded track values (channels × frames). The largest
/// owned creation track is ~1.6M values; this guards allocations driven
/// by corrupt headers.
pub const MAX_TRACK_VALUES: usize = 1 << 24;
/// Upper bound on channels per track.
pub const MAX_CHANNELS: usize = 4096;

fn bad(msg: &'static str) -> FormatError {
    FormatError::InvalidDancer(msg)
}

/// Bounded little-endian cursor shared by the dancer readers. All
/// arithmetic is checked; every read reports truncation instead of
/// panicking.
#[derive(Debug, Clone)]
pub(crate) struct Reader<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    pub(crate) fn new(buf: &'a [u8], pos: usize) -> Self {
        Self { buf, pos }
    }

    pub(crate) fn pos(&self) -> usize {
        self.pos
    }

    pub(crate) fn remaining(&self) -> usize {
        self.buf.len().saturating_sub(self.pos)
    }

    pub(crate) fn take(&mut self, n: usize) -> FormatResult<&'a [u8]> {
        let end = self
            .pos
            .checked_add(n)
            .filter(|&e| e <= self.buf.len())
            .ok_or(FormatError::Truncated {
                offset: self.pos as u64,
                wanted: n,
                had: self.remaining(),
            })?;
        let s = &self.buf[self.pos..end];
        self.pos = end;
        Ok(s)
    }

    pub(crate) fn u32(&mut self) -> FormatResult<u32> {
        let b = self.take(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    pub(crate) fn i32(&mut self) -> FormatResult<i32> {
        Ok(self.u32()? as i32)
    }

    /// A finite float.
    pub(crate) fn f32(&mut self) -> FormatResult<f32> {
        let v = f32::from_bits(self.u32()?);
        if v.is_finite() {
            Ok(v)
        } else {
            Err(bad("non-finite float"))
        }
    }

    /// A non-negative count `≤ max` whose `elem`-byte elements fit in the
    /// remaining data.
    pub(crate) fn count(&mut self, max: usize, elem: usize) -> FormatResult<usize> {
        let at = self.pos;
        let n = self.i32()?;
        let n = usize::try_from(n).map_err(|_| bad("negative count"))?;
        if n > max {
            return Err(bad("count exceeds bound"));
        }
        let bytes = n.checked_mul(elem).ok_or(bad("count overflow"))?;
        if bytes > self.remaining() {
            return Err(FormatError::Truncated {
                offset: at as u64,
                wanted: bytes,
                had: self.remaining(),
            });
        }
        Ok(n)
    }

    pub(crate) fn f32s(&mut self, n: usize) -> FormatResult<Vec<f32>> {
        let bytes = n.checked_mul(4).ok_or(bad("count overflow"))?;
        self.take(bytes)?
            .as_chunks::<4>()
            .0
            .iter()
            .map(|c| {
                let v = f32::from_le_bytes(*c);
                if v.is_finite() {
                    Ok(v)
                } else {
                    Err(bad("non-finite float"))
                }
            })
            .collect()
    }

    pub(crate) fn u32s(&mut self, n: usize) -> FormatResult<Vec<u32>> {
        let bytes = n.checked_mul(4).ok_or(bad("count overflow"))?;
        Ok(self
            .take(bytes)?
            .as_chunks::<4>()
            .0
            .iter()
            .map(|c| u32::from_le_bytes(*c))
            .collect())
    }
}

/// Decode a NUL-terminated Latin-1 string (bytes after the NUL ignored).
pub(crate) fn latin1_until_nul(bytes: &[u8]) -> String {
    let end = bytes.iter().position(|b| *b == 0).unwrap_or(bytes.len());
    bytes[..end].iter().map(|&b| b as char).collect()
}

/// The common 0x60-byte object header.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Header {
    pub flags: u32,
    pub object_type: u32,
    pub version: u32,
    /// Comment block up to its NUL, trimmed of surrounding whitespace.
    pub comment: String,
}

impl Header {
    /// The `N tris` figure of a TriStrip comment, if present.
    pub fn comment_triangle_count(&self) -> Option<usize> {
        let words: Vec<&str> = self
            .comment
            .split(|c: char| c.is_whitespace() || c == ',')
            .filter(|w| !w.is_empty())
            .collect();
        words
            .windows(2)
            .find(|w| w[1] == "tris")
            .and_then(|w| w[0].parse().ok())
    }
}

/// Parse and validate the common header. Byte-swapped objects are
/// rejected: none exist in owned data and their layout is unverified.
pub fn parse_header(bytes: &[u8]) -> FormatResult<Header> {
    if bytes.len() < HEADER_SIZE {
        return Err(FormatError::Truncated {
            offset: 0,
            wanted: HEADER_SIZE,
            had: bytes.len(),
        });
    }
    if &bytes[..4] != MAGIC {
        return Err(FormatError::BadMagic {
            expected: "SQLE".into(),
            found: format!("{:02x?}", &bytes[..4]),
        });
    }
    let mut r = Reader::new(bytes, 4);
    let flags = r.u32()?;
    let object_type = r.u32()?;
    let version = r.u32()?;
    if flags & 1 != 0 {
        return Err(bad("byte-swapped SQLE objects are not supported"));
    }
    Ok(Header {
        flags,
        object_type,
        version,
        comment: latin1_until_nul(&bytes[0x10..HEADER_SIZE])
            .trim()
            .to_owned(),
    })
}

/// How a channel is interpolated.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DataType {
    /// Stored type 0: linear scalar.
    Scalar,
    /// Stored type 1: one of four consecutive `(x, y, z, w)` quaternion
    /// channels, slerped as a group.
    Quaternion,
    /// Stored type 2: linear scalar.
    Scalar2,
}

impl DataType {
    pub fn from_word(w: u32) -> Option<Self> {
        match w {
            0 => Some(Self::Scalar),
            1 => Some(Self::Quaternion),
            2 => Some(Self::Scalar2),
            _ => None,
        }
    }
}

/// Per-channel compression parameters of a compressed track.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChannelEncoding {
    pub byte_count: usize,
    pub bits: u8,
    pub quant_step: f32,
    pub initial: f32,
}

/// A decoded `PlaybackChannel` track.
#[derive(Debug, Clone, PartialEq)]
pub struct PlaybackTrack {
    pub header: Header,
    /// Duration in seconds.
    pub time_span: f32,
    pub channel_count: usize,
    pub frame_count: usize,
    /// Encoder tolerance ("step" in the comment); unused by decoding.
    pub tolerance: f32,
    pub compressed: bool,
    /// Per-channel encodings; empty for raw tracks.
    pub encodings: Vec<ChannelEncoding>,
    pub data_types: Vec<DataType>,
    /// Frame-major values: channel `c` of frame `f` at `f·channelCount + c`.
    pub values: Vec<f32>,
}

/// Unpack `count` MSB-first sign-magnitude codes of `bits` width.
fn unpack_codes(data: &[u8], bits: u8, count: usize, mut each: impl FnMut(i32)) {
    let bits = bits as usize;
    let sign = 1u32 << (bits - 1);
    for i in 0..count {
        let mut v = 0u32;
        let start = i * bits;
        for k in start..start + bits {
            let byte = data[k >> 3];
            v = (v << 1) | u32::from((byte >> (7 - (k & 7))) & 1);
        }
        let mag = (v & (sign - 1)) as i32;
        each(if v & sign != 0 { -mag } else { mag });
    }
}

/// Parse a whole `PlaybackChannel` object (header included).
pub fn parse_playback(bytes: &[u8]) -> FormatResult<PlaybackTrack> {
    let header = parse_header(bytes)?;
    if header.object_type != object_type::PLAYBACK_CHANNEL {
        return Err(bad("object is not a PlaybackChannel"));
    }
    if header.version != 3 {
        return Err(FormatError::UnsupportedVersion(header.version));
    }
    let mut r = Reader::new(bytes, HEADER_SIZE);
    let time_span = r.f32()?;
    let channel_count = usize::try_from(r.i32()?).map_err(|_| bad("negative channel count"))?;
    let frame_count = usize::try_from(r.i32()?).map_err(|_| bad("negative frame count"))?;
    let tolerance = r.f32()?;
    let compressed = r.u32()? != 0;
    if channel_count == 0 || channel_count > MAX_CHANNELS {
        return Err(bad("channel count out of range"));
    }
    if frame_count == 0 {
        return Err(bad("track has no frames"));
    }
    if time_span < 0.0 {
        return Err(bad("negative time span"));
    }
    let total = channel_count
        .checked_mul(frame_count)
        .filter(|&n| n <= MAX_TRACK_VALUES)
        .ok_or(bad("track too large"))?;

    let mut encodings = Vec::new();
    let values = if !compressed {
        r.f32s(total)?
    } else {
        // Each channel needs at least its 16-byte record header.
        if channel_count.saturating_mul(16) > r.remaining() {
            return Err(FormatError::Truncated {
                offset: r.pos() as u64,
                wanted: channel_count * 16,
                had: r.remaining(),
            });
        }
        let mut values = vec![0f32; total];
        let codes = frame_count - 1;
        for c in 0..channel_count {
            let byte_count =
                usize::try_from(r.i32()?).map_err(|_| bad("negative channel byte count"))?;
            let bits = r.i32()?;
            let quant_step = r.f32()?;
            let initial = r.f32()?;
            let bits = match bits {
                0 | 2 | 4 | 8 | 16 => bits as u8,
                _ => return Err(bad("unsupported delta bit width")),
            };
            let data = r.take(byte_count)?;
            values[c] = initial;
            if bits != 0 {
                let needed = (codes * bits as usize).div_ceil(8);
                if data.len() < needed {
                    return Err(bad("delta stream shorter than frame count"));
                }
                let mut sum = 0i64;
                let mut f = 1;
                unpack_codes(data, bits, codes, |d| {
                    sum += i64::from(d);
                    values[f * channel_count + c] =
                        (f64::from(initial) + f64::from(quant_step) * sum as f64) as f32;
                    f += 1;
                });
            } else {
                for f in 1..frame_count {
                    values[f * channel_count + c] = initial;
                }
            }
            if values
                .iter()
                .skip(c)
                .step_by(channel_count)
                .any(|v| !v.is_finite())
            {
                return Err(bad("decoded value is not finite"));
            }
            encodings.push(ChannelEncoding {
                byte_count,
                bits,
                quant_step,
                initial,
            });
        }
        values
    };

    let words = r.u32s(channel_count)?;
    let mut data_types = Vec::with_capacity(channel_count);
    for w in words {
        data_types.push(DataType::from_word(w).ok_or(bad("unknown channel data type"))?);
    }
    let mut c = 0;
    while c < channel_count {
        if data_types[c] == DataType::Quaternion {
            if c + 4 > channel_count
                || data_types[c..c + 4]
                    .iter()
                    .any(|d| *d != DataType::Quaternion)
            {
                return Err(bad("quaternion channels not grouped by four"));
            }
            c += 4;
        } else {
            c += 1;
        }
    }
    if r.remaining() != 0 {
        return Err(bad("trailing bytes after data-type array"));
    }
    Ok(PlaybackTrack {
        header,
        time_span,
        channel_count,
        frame_count,
        tolerance,
        compressed,
        encodings,
        data_types,
        values,
    })
}

/// Normalised linear interpolation fallback threshold for slerp.
const SLERP_NLERP_DOT: f32 = 0.9995;

/// Slerp along the shorter arc between the normalised endpoints, then
/// renormalise.
pub fn slerp(a: [f32; 4], b: [f32; 4], t: f32) -> [f32; 4] {
    let (a, b) = (normalize_quat(a), normalize_quat(b));
    let mut dot: f32 = a.iter().zip(&b).map(|(x, y)| x * y).sum();
    let mut b = b;
    if dot < 0.0 {
        dot = -dot;
        b = b.map(|v| -v);
    }
    let (wa, wb) = if dot > SLERP_NLERP_DOT {
        (1.0 - t, t)
    } else {
        let theta = dot.min(1.0).acos();
        let s = theta.sin();
        (((1.0 - t) * theta).sin() / s, (t * theta).sin() / s)
    };
    normalize_quat([
        wa * a[0] + wb * b[0],
        wa * a[1] + wb * b[1],
        wa * a[2] + wb * b[2],
        wa * a[3] + wb * b[3],
    ])
}

/// Unit-length copy; the identity for a zero quaternion.
pub fn normalize_quat(q: [f32; 4]) -> [f32; 4] {
    let n = q.iter().map(|v| v * v).sum::<f32>().sqrt();
    if n > 1e-12 && n.is_finite() {
        q.map(|v| v / n)
    } else {
        [0.0, 0.0, 0.0, 1.0]
    }
}

impl PlaybackTrack {
    /// One frame's channel values.
    pub fn frame(&self, f: usize) -> &[f32] {
        let f = f.min(self.frame_count - 1);
        &self.values[f * self.channel_count..(f + 1) * self.channel_count]
    }

    /// Channel `c` at frame `f` (frame clamped to the last).
    pub fn value(&self, c: usize, f: usize) -> Option<f32> {
        (c < self.channel_count).then(|| self.frame(f)[c])
    }

    /// Fractional frame position for `t` seconds, clamped to
    /// `[0, frameCount − 1]`.
    pub fn frame_position(&self, t: f32) -> f32 {
        let last = (self.frame_count - 1) as f32;
        if self.time_span <= 0.0 || self.frame_count == 1 || !t.is_finite() {
            return 0.0;
        }
        (t * last / self.time_span).clamp(0.0, last)
    }

    /// Sample every channel at `t` seconds: scalars lerp, quaternion
    /// groups slerp and are renormalised (the stored data drifts slightly
    /// off unit length).
    pub fn sample(&self, t: f32) -> Vec<f32> {
        self.sample_frame(self.frame_position(t))
    }

    /// Sample at a fractional frame position (clamped).
    pub fn sample_frame(&self, pos: f32) -> Vec<f32> {
        let last = self.frame_count - 1;
        let pos = if pos.is_finite() {
            pos.clamp(0.0, last as f32)
        } else {
            0.0
        };
        let i0 = (pos.floor() as usize).min(last);
        let i1 = (i0 + 1).min(last);
        let a = pos - i0 as f32;
        let (f0, f1) = (self.frame(i0), self.frame(i1));
        let mut out = vec![0f32; self.channel_count];
        let mut c = 0;
        while c < self.channel_count {
            if self.data_types[c] == DataType::Quaternion {
                let q0 = [f0[c], f0[c + 1], f0[c + 2], f0[c + 3]];
                let q1 = [f1[c], f1[c + 1], f1[c + 2], f1[c + 3]];
                out[c..c + 4].copy_from_slice(&slerp(q0, q1, a));
                c += 4;
            } else {
                out[c] = f0[c] + (f1[c] - f0[c]) * a;
                c += 1;
            }
        }
        out
    }
}

/// A camera pose decoded from a 16-channel camera-path sample: a
/// row-major 4×4 camera-to-world matrix (element `(r, c)` = channel
/// `4r + c`) in preview units, Y up, in the same world space as the body
/// track's root translation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CameraPose {
    /// Column 0: camera right axis.
    pub right: [f32; 3],
    /// Column 1: camera up axis.
    pub up: [f32; 3],
    /// Column 2: camera back axis; the camera looks along `−back`.
    pub back: [f32; 3],
    /// Column 3: eye position.
    pub eye: [f32; 3],
}

impl CameraPose {
    /// Read a 16-value sample. Returns `None` for any other length.
    pub fn from_sample(s: &[f32]) -> Option<Self> {
        if s.len() != 16 {
            return None;
        }
        let col = |c: usize| [s[c], s[4 + c], s[8 + c]];
        Some(Self {
            right: col(0),
            up: col(1),
            back: col(2),
            eye: col(3),
        })
    }

    /// View direction (`−back`), normalised.
    pub fn forward(&self) -> [f32; 3] {
        normalize3(self.back.map(|v| -v))
    }

    /// Re-orthonormalise the axes (Gram–Schmidt keeping `back`, then
    /// `up`), removing the accumulated quantisation drift.
    pub fn orthonormalized(&self) -> Self {
        let back = normalize3(self.back);
        let up = normalize3(sub3(self.up, scale3(back, dot3(self.up, back))));
        let right = cross3(up, back);
        Self {
            right,
            up,
            back,
            eye: self.eye,
        }
    }
}

pub(crate) fn dot3(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub(crate) fn sub3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub(crate) fn scale3(a: [f32; 3], s: f32) -> [f32; 3] {
    a.map(|v| v * s)
}
pub(crate) fn cross3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
pub(crate) fn normalize3(a: [f32; 3]) -> [f32; 3] {
    let n = dot3(a, a).sqrt();
    if n > 1e-12 && n.is_finite() {
        a.map(|v| v / n)
    } else {
        a
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn header(object_type: u32, version: u32, comment: &str) -> Vec<u8> {
        let mut b = Vec::with_capacity(HEADER_SIZE);
        b.extend_from_slice(MAGIC);
        b.extend_from_slice(&0u32.to_le_bytes());
        b.extend_from_slice(&object_type.to_le_bytes());
        b.extend_from_slice(&version.to_le_bytes());
        let mut c = vec![0xCCu8; 80];
        let text = format!("\n{comment}");
        c[..text.len()].copy_from_slice(text.as_bytes());
        c[text.len()] = 0;
        b.extend_from_slice(&c);
        b
    }

    fn push(b: &mut Vec<u8>, w: impl IntoIterator<Item = u32>) {
        for v in w {
            b.extend_from_slice(&v.to_le_bytes());
        }
    }

    /// Pack sign-magnitude codes MSB first.
    fn pack(codes: &[i32], bits: u32) -> Vec<u8> {
        let mut out = vec![0u8; (codes.len() * bits as usize).div_ceil(8).max(1)];
        let mut k = 0usize;
        for &c in codes {
            let mag = c.unsigned_abs();
            let v = if c < 0 { (1 << (bits - 1)) | mag } else { mag };
            for bit in (0..bits).rev() {
                if (v >> bit) & 1 == 1 {
                    out[k >> 3] |= 0x80 >> (k & 7);
                }
                k += 1;
            }
        }
        out
    }

    struct Chan {
        bits: u32,
        step: f32,
        init: f32,
        codes: Vec<i32>,
    }

    fn compressed(frames: usize, chans: &[Chan], types: &[u32]) -> Vec<u8> {
        let mut b = header(object_type::PLAYBACK_CHANNEL, 3, "MOTION: PBChannel v.3");
        push(
            &mut b,
            [2.0f32.to_bits(), chans.len() as u32, frames as u32],
        );
        push(&mut b, [1e-5f32.to_bits(), 1]);
        for ch in chans {
            let data = if ch.bits == 0 {
                vec![0x5A]
            } else {
                pack(&ch.codes, ch.bits)
            };
            push(
                &mut b,
                [
                    data.len() as u32,
                    ch.bits,
                    ch.step.to_bits(),
                    ch.init.to_bits(),
                ],
            );
            b.extend_from_slice(&data);
        }
        push(&mut b, types.iter().copied());
        b
    }

    fn expect(init: f32, step: f32, codes: &[i32]) -> Vec<f32> {
        let mut v = vec![init];
        let mut s = 0;
        for c in codes {
            s += c;
            v.push(init + step * s as f32);
        }
        v
    }

    #[test]
    fn header_rejects_bad_magic_swap_and_truncation() {
        let h = header(object_type::SKIN, 0x10002, "SKIN: test");
        let p = parse_header(&h).unwrap();
        assert_eq!(p.comment, "SKIN: test");
        assert_eq!(p.object_type, object_type::SKIN);
        assert!(parse_header(&h[..0x5F]).is_err());
        let mut m = h.clone();
        m[0] = b'X';
        assert!(matches!(
            parse_header(&m),
            Err(FormatError::BadMagic { .. })
        ));
        let mut s = h;
        s[4] = 1;
        assert!(parse_header(&s).is_err());
    }

    #[test]
    fn every_delta_width_decodes_sign_magnitude() {
        let frames = 6;
        let chans = [
            Chan {
                bits: 0,
                step: 9.0,
                init: 1.5,
                codes: vec![],
            },
            Chan {
                bits: 2,
                step: 0.5,
                init: 0.0,
                codes: vec![1, -1, 0, 1, 1],
            },
            Chan {
                bits: 4,
                step: 0.25,
                init: 2.0,
                codes: vec![7, -7, 3, 0, -1],
            },
            Chan {
                bits: 8,
                step: 0.1,
                init: -1.0,
                codes: vec![127, -127, -5, 64, 1],
            },
            Chan {
                bits: 16,
                step: 0.001,
                init: 3.0,
                codes: vec![32767, -32767, 300, -2, 0x1234],
            },
        ];
        let b = compressed(frames, &chans, &[0, 2, 0, 0, 0]);
        let t = parse_playback(&b).unwrap();
        assert!(t.compressed);
        assert_eq!((t.channel_count, t.frame_count), (5, 6));
        assert_eq!(t.encodings[0].bits, 0);
        for (c, ch) in chans.iter().enumerate() {
            let want = if ch.bits == 0 {
                vec![ch.init; frames]
            } else {
                expect(ch.init, ch.step, &ch.codes)
            };
            for (f, w) in want.iter().enumerate() {
                let got = t.value(c, f).unwrap();
                assert!((got - w).abs() < 1e-4, "c{c} f{f}: {got} vs {w}");
            }
        }
    }

    #[test]
    fn sixteen_bit_codes_are_big_endian() {
        // One code 0x0102 must decode as +258, not +513 (little-endian).
        let mut b = header(object_type::PLAYBACK_CHANNEL, 3, "");
        push(&mut b, [1.0f32.to_bits(), 1, 2, 0, 1]);
        push(&mut b, [2, 16, 1.0f32.to_bits(), 0]);
        b.extend_from_slice(&[0x01, 0x02]);
        push(&mut b, [0]);
        let t = parse_playback(&b).unwrap();
        assert_eq!(t.value(0, 1), Some(258.0));
        // Sign bit on the high byte.
        let n = b.len();
        b[n - 6] = 0x81;
        assert_eq!(parse_playback(&b).unwrap().value(0, 1), Some(-258.0));
    }

    #[test]
    fn two_bit_codes_pack_first_code_in_top_bits() {
        let mut b = header(object_type::PLAYBACK_CHANNEL, 3, "");
        push(&mut b, [1.0f32.to_bits(), 1, 5, 0, 1]);
        push(&mut b, [1, 2, 1.0f32.to_bits(), 0]);
        // codes: 01 11 00 01 -> +1, -1, 0, +1
        b.push(0b0111_0001);
        push(&mut b, [0]);
        let t = parse_playback(&b).unwrap();
        let v: Vec<f32> = (0..5).map(|f| t.value(0, f).unwrap()).collect();
        assert_eq!(v, [0.0, 1.0, 0.0, 0.0, 1.0]);
    }

    #[test]
    fn raw_tracks_are_frame_major() {
        let mut b = header(object_type::PLAYBACK_CHANNEL, 3, "");
        push(&mut b, [1.0f32.to_bits(), 2, 3, 0, 0]);
        push(&mut b, [0., 10., 1., 11., 2., 12.].map(f32::to_bits));
        push(&mut b, [0, 0]);
        let t = parse_playback(&b).unwrap();
        assert_eq!(t.value(1, 2), Some(12.0));
        assert_eq!(t.frame(1), [1.0, 11.0]);
        // t=0.25 s over 1 s span and 3 frames → position 0.5.
        assert_eq!(t.sample(0.25), vec![0.5, 10.5]);
        assert_eq!(t.sample(99.0), vec![2.0, 12.0]);
        assert_eq!(t.sample(-1.0), vec![0.0, 10.0]);
    }

    #[test]
    fn quaternion_groups_slerp_and_renormalise() {
        let s = std::f32::consts::FRAC_1_SQRT_2;
        let mut b = header(object_type::PLAYBACK_CHANNEL, 3, "");
        push(&mut b, [1.0f32.to_bits(), 5, 2, 0, 0]);
        // Frame 0: identity, frame 1: 90° about Y (slightly off unit).
        push(&mut b, [0., 0., 0., 1., 4.].map(f32::to_bits));
        push(&mut b, [0., s * 1.01, 0., s * 1.01, 8.].map(f32::to_bits));
        push(&mut b, [1, 1, 1, 1, 0]);
        let t = parse_playback(&b).unwrap();
        let m = t.sample(0.5);
        let half = (std::f32::consts::FRAC_PI_8).sin();
        assert!((m[1] - half).abs() < 1e-5, "{m:?}");
        assert!((m[3] - std::f32::consts::FRAC_PI_8.cos()).abs() < 1e-5);
        assert_eq!(m[4], 6.0);
        let end = t.sample(1.0);
        let len = end[..4].iter().map(|v| v * v).sum::<f32>().sqrt();
        assert!((len - 1.0).abs() < 1e-6);
        // Shortest arc: a negated endpoint gives the same rotation.
        let q = slerp([0., 0., 0., 1.], [0., -s, 0., -s], 0.5);
        assert!((q[1] - half).abs() < 1e-5 && q[3] > 0.92, "{q:?}");
    }

    #[test]
    fn rejects_corruption_and_truncation() {
        let chans = [
            Chan {
                bits: 8,
                step: 0.1,
                init: 0.0,
                codes: vec![1, 2, 3],
            },
            Chan {
                bits: 16,
                step: 0.1,
                init: 0.0,
                codes: vec![1, 2, 3],
            },
        ];
        let b = compressed(4, &chans, &[0, 0]);
        assert!(parse_playback(&b).is_ok());
        for n in 0..b.len() {
            assert!(parse_playback(&b[..n]).is_err(), "prefix {n}");
        }
        let mut extra = b.clone();
        extra.push(0);
        assert!(parse_playback(&extra).is_err());
        let at = HEADER_SIZE + 20;
        let set = |off: usize, v: u32| {
            let mut c = b.clone();
            c[off..off + 4].copy_from_slice(&v.to_le_bytes());
            c
        };
        assert!(parse_playback(&set(at + 4, 3)).is_err()); // bit width 3
        assert!(parse_playback(&set(at, 2)).is_err()); // byteCount too short
        assert!(parse_playback(&set(at, u32::MAX)).is_err()); // negative
        assert!(parse_playback(&set(at + 8, f32::NAN.to_bits())).is_err());
        assert!(parse_playback(&set(HEADER_SIZE + 4, 0)).is_err()); // no channels
        assert!(parse_playback(&set(HEADER_SIZE + 4, 9999)).is_err());
        assert!(parse_playback(&set(HEADER_SIZE + 8, 0)).is_err()); // no frames
        assert!(parse_playback(&set(HEADER_SIZE + 8, 0x7FFF_FFFF)).is_err());
        assert!(parse_playback(&set(8, object_type::SKIN)).is_err());
        assert!(parse_playback(&set(12, 4)).is_err());
        let n = b.len();
        assert!(parse_playback(&set(n - 4, 7)).is_err()); // data type
        assert!(parse_playback(&set(n - 4, 1)).is_err()); // lone quaternion
    }

    #[test]
    fn camera_pose_reads_columns() {
        let m = [
            1., 0., 0., 9.6, //
            0., 1., 0., 3.8, //
            0., 0., 1., -87.5, //
            0., 0., 0., 1.,
        ];
        let c = CameraPose::from_sample(&m).unwrap();
        assert_eq!(c.eye, [9.6, 3.8, -87.5]);
        assert_eq!(c.forward(), [0., 0., -1.]);
        let o = c.orthonormalized();
        assert_eq!(o.right, [1., 0., 0.]);
        assert!(CameraPose::from_sample(&m[..15]).is_none());
    }

    #[test]
    fn comment_triangle_count_parses() {
        let h = Header {
            flags: 0,
            object_type: object_type::TRISTRIP,
            version: 2,
            comment: "SHAPE: TriStrip v.2, 354 tris, 504 codes, 208 verts".into(),
        };
        assert_eq!(h.comment_triangle_count(), Some(354));
    }
}
