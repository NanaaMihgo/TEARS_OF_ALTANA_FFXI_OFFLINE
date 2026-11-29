//! Stage S3t: the ATRAC3 payload of a format-3 `SeWave` (`.spw`) file, as
//! worked out empirically from the ten owned format-3 emote waves and the
//! header fields of [`crate::sewave`] (no decoder source was consulted).
//! This module only re-frames the payload; the engine does not decode
//! ATRAC3 itself. A bake tool hands [`riff`]'s output to an external
//! decoder and checks the PCM it gets back with [`check_decoded`].
//!
//! Layout, as observed:
//! - `length` (0x14) counts sample frames; it is always a multiple of the
//!   1024-sample ATRAC3 frame, and the loop start (0x18) is in samples.
//! - Each frame holds one 0xC0-byte sound unit per channel, channels in
//!   order (mono 0xC0, stereo 0x180 bytes per frame, no joint stereo), so
//!   the payload is exactly `length / 1024 × channels × 0xC0` bytes.
//! - Every unit is XOR-masked with a per-file, per-channel 0xC0-byte mask
//!   that repeats for every frame. The first frame of every owned file is
//!   the encoder's silent unit [`SILENT_UNIT`] (`a0 02 4e 9f` then zeros:
//!   sound-unit id 0x28, one band, two empty tonal groups, one empty
//!   subband), so the mask is that frame XOR the silent unit. Unmasked,
//!   every unit starts with the sound-unit id 0x28 in its top six bits.
//! - The rate is the header's `(w1C + w20) mod 2³¹` (48000 in every file).
use crate::sewave::{parse_header, Encoding, Header, HEADER_SIZE, SEWAVE_MAGIC};
use crate::{FormatError, FormatResult};

/// Bytes of one channel's sound unit in a frame.
pub const UNIT_BYTES: usize = 0xC0;
/// Samples per channel in one ATRAC3 frame.
pub const FRAME_SAMPLES: usize = 1024;
/// The sound-unit id in the top six bits of every unmasked unit.
pub const SOUND_UNIT_ID: u8 = 0x28;
/// WAVE format tag of ATRAC3.
pub const FORMAT_TAG: u16 = 0x0270;
/// The 14 bytes of WAVE extradata after `cbSize`: version 1, 0x1000
/// samples (two channels' worth of a frame), coding mode 0 twice (no
/// joint stereo), then 1 and 0.
pub const EXTRADATA: [u8; 14] = [1, 0, 0, 0x10, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0];
/// Largest share of full-scale samples a decode may have (1 %).
pub const MAX_CLIPPED_PER_MILLE: usize = 10;
/// A decode whose RMS reaches half of full scale is garbage, not a sound.
pub const MAX_RMS: f64 = 16384.0;

/// The encoder's silent sound unit: the first frame of every owned file.
pub const SILENT_UNIT: [u8; UNIT_BYTES] = {
    let mut u = [0u8; UNIT_BYTES];
    u[0] = 0xA0;
    u[1] = 0x02;
    u[2] = 0x4E;
    u[3] = 0x9F;
    u
};

fn invalid(msg: &'static str) -> FormatError {
    FormatError::InvalidAudio(msg)
}

/// Frame layout of a format-3 file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Layout {
    pub channels: usize,
    pub frames: usize,
    /// Bytes per frame (0xC0 per channel).
    pub block_align: usize,
}

/// Parse and check the header and frame layout of a whole format-3 file.
pub fn layout(b: &[u8]) -> FormatResult<(Header, Layout)> {
    let h = parse_header(b)?;
    if h.encoding != Encoding::Atrac3 {
        return Err(invalid("SeWave is not ATRAC3"));
    }
    let channels = h.channels as usize;
    let length = h.length as usize;
    if length == 0 || !length.is_multiple_of(FRAME_SAMPLES) {
        return Err(invalid("SeWave ATRAC3 length is not whole frames"));
    }
    let frames = length / FRAME_SAMPLES;
    let block_align = UNIT_BYTES * channels;
    // A mask needs the silent first frame plus at least one more.
    if frames < 2 || b.len() - HEADER_SIZE != frames * block_align {
        return Err(invalid("SeWave ATRAC3 payload size"));
    }
    Ok((
        h,
        Layout {
            channels,
            frames,
            block_align,
        },
    ))
}

/// The unmasked frames of a whole format-3 file, checked to start every
/// unit with the sound-unit id.
pub fn unmask(b: &[u8]) -> FormatResult<Vec<u8>> {
    let (_, l) = layout(b)?;
    let data = &b[HEADER_SIZE..];
    let mask: Vec<u8> = data[..l.block_align]
        .iter()
        .enumerate()
        .map(|(i, x)| x ^ SILENT_UNIT[i % UNIT_BYTES])
        .collect();
    let out: Vec<u8> = data
        .iter()
        .enumerate()
        .map(|(i, x)| x ^ mask[i % l.block_align])
        .collect();
    if out
        .as_chunks::<UNIT_BYTES>()
        .0
        .iter()
        .any(|u| u[0] >> 2 != SOUND_UNIT_ID)
    {
        return Err(invalid("SeWave ATRAC3 unit id after unmasking"));
    }
    Ok(out)
}

/// A RIFF/WAVE image of ATRAC3 frames (format tag 0x0270 with
/// [`EXTRADATA`]).
pub fn riff_from_frames(rate: u32, channels: u16, block_align: u16, frames: &[u8]) -> Vec<u8> {
    let bytes_per_sec = u32::from(block_align) * rate / FRAME_SAMPLES as u32;
    let mut fmt = Vec::with_capacity(18 + EXTRADATA.len());
    fmt.extend(FORMAT_TAG.to_le_bytes());
    fmt.extend(channels.to_le_bytes());
    fmt.extend(rate.to_le_bytes());
    fmt.extend(bytes_per_sec.to_le_bytes());
    fmt.extend(block_align.to_le_bytes());
    fmt.extend(0u16.to_le_bytes()); // bits per sample: compressed
    fmt.extend((EXTRADATA.len() as u16).to_le_bytes());
    fmt.extend(EXTRADATA);
    let mut b = Vec::with_capacity(28 + fmt.len() + frames.len());
    b.extend(b"RIFF");
    b.extend(((4 + 8 + fmt.len() + 8 + frames.len()) as u32).to_le_bytes());
    b.extend(b"WAVE");
    b.extend(b"fmt ");
    b.extend((fmt.len() as u32).to_le_bytes());
    b.extend(&fmt);
    b.extend(b"data");
    b.extend((frames.len() as u32).to_le_bytes());
    b.extend(frames);
    b
}

/// The RIFF/WAVE image of a whole format-3 file's unmasked frames.
pub fn riff(b: &[u8]) -> FormatResult<Vec<u8>> {
    let (h, l) = layout(b)?;
    let frames = unmask(b)?;
    Ok(riff_from_frames(
        h.rate,
        h.channels as u16,
        l.block_align as u16,
        &frames,
    ))
}

/// Check an external decode (interleaved PCM16 at the header's channel
/// count) against the header: within one frame of `length` sample frames
/// (cut or zero-padded to exactly `length`), at most 1 % full-scale
/// samples, an RMS below half scale and not silent. Returns it mono
/// (stereo mixed as the floor of the channel mean).
pub fn check_decoded(h: &Header, interleaved: &[i16]) -> FormatResult<Vec<i16>> {
    if h.encoding != Encoding::Atrac3 || !(1..=2).contains(&h.channels) {
        return Err(invalid("SeWave decode of a non-ATRAC3 header"));
    }
    let ch = h.channels as usize;
    let length = h.length as usize;
    if !interleaved.len().is_multiple_of(ch) {
        return Err(invalid("SeWave ATRAC3 decode channel count"));
    }
    let frames = interleaved.len() / ch;
    if frames.abs_diff(length) > FRAME_SAMPLES {
        return Err(invalid("SeWave ATRAC3 decode duration"));
    }
    let clipped = interleaved
        .iter()
        .filter(|s| s.unsigned_abs() >= 32767)
        .count();
    if clipped * 1000 > interleaved.len() * MAX_CLIPPED_PER_MILLE {
        return Err(invalid("SeWave ATRAC3 decode clips"));
    }
    let mut mono: Vec<i16> = interleaved
        .chunks_exact(ch)
        .map(|f| (f.iter().map(|&s| i32::from(s)).sum::<i32>() >> (ch - 1)) as i16)
        .collect();
    mono.resize(length, 0);
    let energy: f64 = mono.iter().map(|&s| f64::from(s) * f64::from(s)).sum();
    let rms = (energy / length as f64).sqrt();
    if rms >= MAX_RMS || mono.iter().all(|&s| s == 0) {
        return Err(invalid("SeWave ATRAC3 decode is not a plausible sound"));
    }
    Ok(mono)
}

/// A format-1 (PCM16) mono `SeWave` image of a checked decode: the source
/// header's wave id, loop start (samples), volume index and flags; the rate
/// stored as `(rate, 0)`.
pub fn pcm16_image(h: &Header, mono: &[i16]) -> FormatResult<Vec<u8>> {
    if mono.len() != h.length as usize || mono.is_empty() {
        return Err(invalid("SeWave decoded length"));
    }
    let size = HEADER_SIZE + 2 * mono.len();
    let mut b = vec![0u8; HEADER_SIZE];
    b[..8].copy_from_slice(SEWAVE_MAGIC);
    for (at, v) in [
        (0x08, size as u32),
        (0x0C, 1),
        (0x10, h.wave_id),
        (0x14, h.length),
        (0x18, h.loop_start.unwrap_or(u32::MAX)),
        (0x1C, h.rate),
        (0x20, 0),
        (0x24, HEADER_SIZE as u32),
    ] {
        b[at..at + 4].copy_from_slice(&v.to_le_bytes());
    }
    b[0x28] = h.volume_index;
    b[0x29] = h.flags;
    b[0x2A] = 1;
    b[0x2B] = 16;
    b.reserve(2 * mono.len());
    for s in mono {
        b.extend(s.to_le_bytes());
    }
    // The image must read back as what it claims.
    let back = parse_header(&b)?;
    if back.encoding != Encoding::Pcm16 || back.wave_id != h.wave_id || back.channels != 1 {
        return Err(invalid("SeWave decoded image header"));
    }
    Ok(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A synthetic format-3 file: `frames` frames of `units` (the first is
    /// replaced by the silent unit), masked with `mask`.
    fn synthetic(channels: u8, frames: usize, mask: &[u8], loop_start: i32) -> Vec<u8> {
        let ba = UNIT_BYTES * channels as usize;
        assert_eq!(mask.len(), ba);
        let mut plain = Vec::new();
        for f in 0..frames {
            for c in 0..channels as usize {
                let mut u = SILENT_UNIT;
                if f > 0 {
                    // Sound-unit id with a varying band count and body.
                    u[0] = (SOUND_UNIT_ID << 2) | (f % 4) as u8;
                    for (i, b) in u.iter_mut().enumerate().skip(1) {
                        *b = (i * 7 + f * 13 + c * 29) as u8;
                    }
                }
                plain.extend(u);
            }
        }
        let data: Vec<u8> = plain
            .iter()
            .enumerate()
            .map(|(i, x)| x ^ mask[i % ba])
            .collect();
        let mut b = vec![0u8; HEADER_SIZE];
        b[..8].copy_from_slice(SEWAVE_MAGIC);
        let size = (HEADER_SIZE + data.len()) as u32;
        for (at, v) in [
            (0x08, size),
            (0x0C, 3),
            (0x10, 41014),
            (0x14, (frames * FRAME_SAMPLES) as u32),
            (0x18, loop_start as u32),
            (0x1C, 0xA174_0DAB),
            (0x20, 0x5E8C_ADD5),
            (0x24, 0x30),
        ] {
            b[at..at + 4].copy_from_slice(&v.to_le_bytes());
        }
        b[0x29] = 0x80;
        b[0x2A] = channels;
        b[0x2B] = 16;
        b.extend(data);
        b
    }

    fn mask(n: usize, seed: u32) -> Vec<u8> {
        let mut x = seed;
        (0..n)
            .map(|_| {
                x = x.wrapping_mul(1_103_515_245).wrapping_add(12345);
                (x >> 16) as u8
            })
            .collect()
    }

    #[test]
    fn unmask_recovers_every_unit_mono_and_stereo() {
        for channels in [1u8, 2] {
            let ba = UNIT_BYTES * channels as usize;
            let m = mask(ba, 7 + channels as u32);
            let b = synthetic(channels, 5, &m, -1);
            let (h, l) = layout(&b).unwrap();
            assert_eq!(h.rate, 48000);
            assert_eq!(
                (l.channels, l.frames, l.block_align),
                (channels as usize, 5, ba)
            );
            let out = unmask(&b).unwrap();
            assert_eq!(out.len(), 5 * ba);
            for c in 0..channels as usize {
                assert_eq!(out[c * UNIT_BYTES..(c + 1) * UNIT_BYTES], SILENT_UNIT);
            }
            for f in 1..5 {
                for c in 0..channels as usize {
                    let u = &out[f * ba + c * UNIT_BYTES..];
                    assert_eq!(u[0], 0xA0 | (f % 4) as u8);
                    assert_eq!(u[5], (5 * 7 + f * 13 + c * 29) as u8);
                }
            }
        }
    }

    #[test]
    fn layout_and_mask_reject_corruption() {
        let m = mask(UNIT_BYTES, 3);
        let good = synthetic(1, 4, &m, 100);
        assert!(unmask(&good).is_ok());
        // Payload one byte short / one frame only / not ATRAC3.
        let mut short = good[..good.len() - 1].to_vec();
        let n = short.len() as u32;
        short[8..12].copy_from_slice(&n.to_le_bytes());
        assert!(layout(&short).is_err());
        let one = synthetic(1, 1, &m, -1);
        assert!(layout(&one).is_err());
        let mut adpcm = good.clone();
        adpcm[0x0C] = 0;
        assert!(layout(&adpcm).is_err());
        // Length not whole frames.
        let mut odd = good.clone();
        odd[0x14..0x18].copy_from_slice(&(4 * 1024 - 1u32).to_le_bytes());
        assert!(layout(&odd).is_err());
        // A first frame that is not the silent unit breaks every later id.
        let mut loud = good.clone();
        loud[HEADER_SIZE] ^= 0x80;
        assert!(unmask(&loud).is_err());
        // A later unit with a wrong id.
        let mut bad = good;
        bad[HEADER_SIZE + 2 * UNIT_BYTES] ^= 0x04;
        assert!(unmask(&bad).is_err());
    }

    #[test]
    fn riff_carries_the_atrac3_format_and_frames() {
        let m = mask(2 * UNIT_BYTES, 11);
        let b = synthetic(2, 3, &m, -1);
        let w = riff(&b).unwrap();
        let frames = unmask(&b).unwrap();
        assert_eq!(&w[..4], b"RIFF");
        assert_eq!(
            u32::from_le_bytes(w[4..8].try_into().unwrap()) as usize,
            w.len() - 8
        );
        assert_eq!(&w[8..16], b"WAVEfmt ");
        assert_eq!(u32::from_le_bytes(w[16..20].try_into().unwrap()), 32);
        let fmt = &w[20..52];
        assert_eq!(u16::from_le_bytes([fmt[0], fmt[1]]), FORMAT_TAG);
        assert_eq!(u16::from_le_bytes([fmt[2], fmt[3]]), 2);
        assert_eq!(u32::from_le_bytes(fmt[4..8].try_into().unwrap()), 48000);
        assert_eq!(
            u32::from_le_bytes(fmt[8..12].try_into().unwrap()),
            384 * 48000 / 1024
        );
        assert_eq!(u16::from_le_bytes([fmt[12], fmt[13]]), 384);
        assert_eq!(u16::from_le_bytes([fmt[16], fmt[17]]), 14);
        assert_eq!(fmt[18..], EXTRADATA);
        assert_eq!(&w[52..56], b"data");
        assert_eq!(
            u32::from_le_bytes(w[56..60].try_into().unwrap()) as usize,
            frames.len()
        );
        assert_eq!(w[60..], frames[..]);
    }

    fn tone(n: usize, ch: usize, amp: f64) -> Vec<i16> {
        (0..n * ch)
            .map(|i| ((i / ch) as f64 * 0.05).sin() * amp + if i % ch == 1 { 2.0 } else { 0.0 })
            .map(|v| v as i16)
            .collect()
    }

    #[test]
    fn decoded_pcm_is_checked_mixed_and_stored_as_pcm16() {
        let m = mask(UNIT_BYTES, 5);
        let b = synthetic(1, 4, &m, 100);
        let h = parse_header(&b).unwrap();
        let mono = check_decoded(&h, &tone(4096, 1, 8000.0)).unwrap();
        assert_eq!(mono.len(), 4096);
        // Within one frame: cut or zero-padded to the header length.
        assert_eq!(
            check_decoded(&h, &tone(4096 + 1024, 1, 8000.0))
                .unwrap()
                .len(),
            4096
        );
        let padded = check_decoded(&h, &tone(3072, 1, 8000.0)).unwrap();
        assert_eq!((padded.len(), padded[4095]), (4096, 0));
        assert!(check_decoded(&h, &tone(3071, 1, 8000.0)).is_err());
        assert!(check_decoded(&h, &tone(5121, 1, 8000.0)).is_err());
        // Silence, garbage-level RMS and clipping are refused.
        assert!(check_decoded(&h, &vec![0; 4096]).is_err());
        let noise: Vec<i16> = (0..4096)
            .map(|i| if i % 2 == 0 { 30000 } else { -30000 })
            .collect();
        assert!(check_decoded(&h, &noise).is_err());
        let mut clip = tone(4096, 1, 8000.0);
        for s in clip.iter_mut().take(41) {
            *s = i16::MAX;
        }
        assert!(check_decoded(&h, &clip).is_err());
        clip[40] = 0;
        assert!(check_decoded(&h, &clip).is_ok());
        // Stereo: floor of the channel mean.
        let stereo = synthetic(2, 4, &mask(2 * UNIT_BYTES, 9), -1);
        let hs = parse_header(&stereo).unwrap();
        let mut pcm = tone(4096, 2, 8000.0);
        pcm[0] = -3;
        pcm[1] = 0;
        let mixed = check_decoded(&hs, &pcm).unwrap();
        assert_eq!(mixed[0], -2);
        assert_eq!(
            mixed[1],
            ((i32::from(pcm[2]) + i32::from(pcm[3])) >> 1) as i16
        );
        assert!(check_decoded(&hs, &pcm[1..]).is_err());
        // The PCM16 image decodes back to the same samples and loop.
        let img = pcm16_image(&h, &mono).unwrap();
        let music = crate::sewave::decode(&img).unwrap();
        assert_eq!(
            (music.rate, music.channels, music.loop_start),
            (48000, 1, Some(100))
        );
        assert_eq!(music.samples, mono);
        let back = parse_header(&img).unwrap();
        assert_eq!(
            (back.wave_id, back.flags, back.encoding),
            (41014, 0x80, Encoding::Pcm16)
        );
        assert!(pcm16_image(&h, &mono[1..]).is_err());
        // Non-ATRAC3 headers are refused.
        let pcm_header = parse_header(&img).unwrap();
        assert!(check_decoded(&pcm_header, &mono).is_err());
    }
}
