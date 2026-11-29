//! Stage S4d: BGW music streams of version 3 (ATRAC3, masked), from the
//! clean-room SPEC-bgw3 (layout and rules only). This module re-frames the
//! payload; the engine does not decode ATRAC3 itself. A bake tool hands
//! [`riff`]'s output to an external decoder and checks the PCM it returns
//! with [`check_decoded`].
//!
//! - The 48-byte header is the v0 layout with version 3: 0x18 = samples per
//!   channel (a multiple of 1024), 0x1C = loop start in samples (`u32::MAX`
//!   = play once), rate = `(u32@0x20 + u32@0x24) & 0x7FFF_FFFF`, 0x2E =
//!   channels, 0x2F = frame mode (1 → 0x130, 2 → 0xC0, else 0x180 bytes).
//! - Every frame is XOR-masked (little-endian words) with a keystream
//!   restarted per frame: seed = u32@0x24, word 0 = `rotl(seed, 11)`, next
//!   = `prev + rotl(prev, 3)`.
//! - The last three frames of the non-looping tracks are stored unmasked;
//!   per sound unit, the unmasked bytes are used if they carry the
//!   sound-unit id, else the raw bytes if those do, else a silent unit.
//! - Lookup: `sound/`, `sound2/` … `sound9/`; the first file that opens wins.
use crate::bgw::{validate_pcm, Music};
use crate::sewave_atrac3::{
    riff_from_frames, FRAME_SAMPLES, MAX_CLIPPED_PER_MILLE, MAX_RMS, SILENT_UNIT, SOUND_UNIT_ID,
};
use crate::{FormatError, FormatResult};

pub const HEADER_SIZE: usize = 0x30;
pub const VERSION: u32 = 3;
/// Key words the client builds (a 0x180 frame uses the first 96).
pub const KEY_WORDS: usize = 100;
/// Install folders in the client's search order.
pub const SOUND_FOLDERS: [&str; 9] = [
    "sound", "sound2", "sound3", "sound4", "sound5", "sound6", "sound7", "sound8", "sound9",
];

fn invalid(msg: &'static str) -> FormatError {
    FormatError::InvalidAudio(msg)
}

/// Install-relative candidate paths of `musicNNN.bgw` in the client's
/// search order; the first one that opens is the track.
pub fn music_paths(track: u16) -> [String; 9] {
    SOUND_FOLDERS.map(|folder| format!("{folder}/win/music/data/music{track:03}.bgw"))
}

/// A checked v3 header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Header {
    pub track: u32,
    /// Samples per channel.
    pub samples: u32,
    pub loop_start: Option<u32>,
    pub rate: u32,
    pub seed: u32,
    pub volume: u8,
    pub channels: u16,
    pub frame_bytes: usize,
    pub frames: usize,
}

/// The BGW version word, if `b` starts with the BGMStream magic.
pub fn version(b: &[u8]) -> Option<u32> {
    (b.len() >= 16 && b[..10] == *b"BGMStream\0")
        .then(|| u32::from_le_bytes(b[12..16].try_into().unwrap()))
}

/// Parse and check the header and frame layout of a whole v3 file.
pub fn parse_header(b: &[u8]) -> FormatResult<Header> {
    if b.len() < HEADER_SIZE {
        return Err(invalid("short BGW header"));
    }
    match version(b) {
        None => return Err(invalid("BGW magic")),
        Some(VERSION) => {}
        Some(v) => return Err(FormatError::UnsupportedVersion(v)),
    }
    let word = |at: usize| u32::from_le_bytes(b[at..at + 4].try_into().unwrap());
    if word(0x10) as usize != b.len() || word(0x28) as usize != HEADER_SIZE || b[0x2D] != 16 {
        return Err(invalid("unsupported BGW v3 layout"));
    }
    let rate = word(0x20).wrapping_add(word(0x24)) & 0x7FFF_FFFF;
    let channels = b[0x2E] as usize;
    if !(8000..=96000).contains(&rate) || !(1..=2).contains(&channels) {
        return Err(invalid("invalid BGW v3 rate/channels"));
    }
    // Modes 1 (0x130) and 2 (0xC0, joint stereo) are in the client but no
    // owned file uses them and their decoder setup is unknown.
    if matches!(b[0x2F], 1 | 2) {
        return Err(invalid("unsupported BGW v3 frame mode"));
    }
    let frame_bytes: usize = 0x180;
    if !frame_bytes.is_multiple_of(channels) || frame_bytes / channels > SILENT_UNIT.len() {
        return Err(invalid("BGW v3 frame does not split into units"));
    }
    let samples = word(0x18);
    if samples == 0 || !(samples as usize).is_multiple_of(FRAME_SAMPLES) {
        return Err(invalid("BGW v3 samples are not whole frames"));
    }
    let frames = samples as usize / FRAME_SAMPLES;
    if frames.checked_mul(frame_bytes) != Some(b.len() - HEADER_SIZE) {
        return Err(invalid("BGW v3 payload size"));
    }
    let loop_start = match word(0x1C) {
        u32::MAX => None,
        l if l < samples => Some(l),
        _ => return Err(invalid("BGW v3 loop outside stream")),
    };
    Ok(Header {
        track: word(0x14),
        samples,
        loop_start,
        rate,
        seed: word(0x24),
        volume: b[0x2C],
        channels: channels as u16,
        frame_bytes,
        frames,
    })
}

/// The per-frame keystream of `seed`.
pub fn key(seed: u32) -> [u32; KEY_WORDS] {
    let mut k = [0u32; KEY_WORDS];
    k[0] = seed.rotate_left(11);
    for i in 1..KEY_WORDS {
        k[i] = k[i - 1].wrapping_add(k[i - 1].rotate_left(3));
    }
    k
}

/// XOR one frame with the keystream (little-endian words; involutive).
pub fn mask_frame(frame: &mut [u8], key: &[u32; KEY_WORDS]) {
    for (word, k) in frame.as_chunks_mut::<4>().0.iter_mut().zip(key) {
        *word = (u32::from_le_bytes(*word) ^ k).to_le_bytes();
    }
}

/// Unmasked frames and how each unit was recovered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unmasked {
    pub frames: Vec<u8>,
    /// Units already stored unmasked (used raw).
    pub raw_units: usize,
    /// Units neither way carrying the sound-unit id (replaced by silence).
    pub silent_units: usize,
}

fn is_unit(u: &[u8]) -> bool {
    u[0] >> 2 == SOUND_UNIT_ID
}

/// Unmask a whole v3 file with the per-unit fallback.
pub fn unmask(b: &[u8]) -> FormatResult<(Header, Unmasked)> {
    let h = parse_header(b)?;
    let k = key(h.seed);
    let unit = h.frame_bytes / h.channels as usize;
    let mut frames = b[HEADER_SIZE..].to_vec();
    let (mut raw_units, mut silent_units) = (0, 0);
    for (masked, raw) in frames
        .chunks_exact_mut(h.frame_bytes)
        .zip(b[HEADER_SIZE..].chunks_exact(h.frame_bytes))
    {
        mask_frame(masked, &k);
        for (u, r) in masked.chunks_exact_mut(unit).zip(raw.chunks_exact(unit)) {
            if is_unit(u) {
                continue;
            }
            if is_unit(r) {
                u.copy_from_slice(r);
                raw_units += 1;
            } else {
                u.copy_from_slice(&SILENT_UNIT[..unit]);
                silent_units += 1;
            }
        }
    }
    // A wrong key would leave (almost) every unit unrecognised.
    if silent_units * 100 > h.frames * h.channels as usize {
        return Err(invalid("BGW v3 units do not unmask"));
    }
    Ok((
        h,
        Unmasked {
            frames,
            raw_units,
            silent_units,
        },
    ))
}

/// The RIFF/WAVE (ATRAC3, tag 0x0270) image of a whole v3 file's unmasked
/// frames, for an external decoder.
pub fn riff(b: &[u8]) -> FormatResult<(Header, Unmasked, Vec<u8>)> {
    let (h, u) = unmask(b)?;
    let wav = riff_from_frames(h.rate, h.channels, h.frame_bytes as u16, &u.frames);
    Ok((h, u, wav))
}

/// Check an external decode (interleaved PCM16) against the header: within
/// one frame of the sample count (cut or zero-padded to exactly it), at
/// most 1 % full-scale samples, not silent and an RMS below half scale.
pub fn check_decoded(h: &Header, mut interleaved: Vec<i16>) -> FormatResult<Music> {
    let ch = h.channels as usize;
    if !interleaved.len().is_multiple_of(ch) {
        return Err(invalid("BGW v3 decode channel count"));
    }
    let samples = h.samples as usize;
    if (interleaved.len() / ch).abs_diff(samples) > FRAME_SAMPLES {
        return Err(invalid("BGW v3 decode length"));
    }
    interleaved.resize(samples * ch, 0);
    let clipped = interleaved
        .iter()
        .filter(|s| s.unsigned_abs() >= 32767)
        .count();
    if clipped * 1000 > interleaved.len() * MAX_CLIPPED_PER_MILLE {
        return Err(invalid("BGW v3 decode clips"));
    }
    let energy: f64 = interleaved
        .iter()
        .map(|&s| f64::from(s) * f64::from(s))
        .sum();
    let rms = (energy / interleaved.len() as f64).sqrt();
    if rms >= MAX_RMS || interleaved.iter().all(|&s| s == 0) {
        return Err(invalid("BGW v3 decode is not plausible music"));
    }
    let loop_start = h.loop_start.map(|l| l as usize);
    validate_pcm(h.rate, h.channels, loop_start, interleaved.len())?;
    Ok(Music {
        rate: h.rate,
        channels: h.channels,
        loop_start,
        samples: interleaved,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A synthetic v3 file of `frames` plain frames, masked with `seed`,
    /// the last `plain_tail` frames left unmasked.
    fn synthetic(
        frames: usize,
        seed: u32,
        loop_start: u32,
        plain_tail: usize,
    ) -> (Vec<u8>, Vec<u8>) {
        let mut plain = Vec::new();
        for f in 0..frames {
            for c in 0..2usize {
                let mut u = SILENT_UNIT;
                u[0] = (SOUND_UNIT_ID << 2) | (f % 4) as u8;
                for (i, b) in u.iter_mut().enumerate().skip(1) {
                    *b = (i * 7 + f * 13 + c * 29) as u8;
                }
                plain.extend(u);
            }
        }
        let k = key(seed);
        let mut data = plain.clone();
        for (i, frame) in data.as_chunks_mut::<0x180>().0.iter_mut().enumerate() {
            if i + plain_tail < frames {
                mask_frame(frame, &k);
            }
        }
        let mut b = vec![0u8; HEADER_SIZE];
        b[..12].copy_from_slice(b"BGMStream\0\0\0");
        let rate_a = 44100u32.wrapping_sub(seed) | 0x8000_0000;
        for (at, v) in [
            (0x0C, 3),
            (0x10, (HEADER_SIZE + data.len()) as u32),
            (0x14, 900),
            (0x18, (frames * FRAME_SAMPLES) as u32),
            (0x1C, loop_start),
            (0x20, rate_a),
            (0x24, seed),
            (0x28, 0x30),
        ] {
            b[at..at + 4].copy_from_slice(&v.to_le_bytes());
        }
        b[0x2C] = 0x7F;
        b[0x2D] = 16;
        b[0x2E] = 2;
        b.extend(data);
        (b, plain)
    }

    #[test]
    fn keystream_follows_the_spec_recurrence() {
        let k = key(0x8000_0001);
        assert_eq!(k[0], 0x8000_0001u32.rotate_left(11));
        assert_eq!(k[0], 0x0000_0C00);
        assert_eq!(k[1], 0x0C00 + 0x6000);
        for i in 1..KEY_WORDS {
            assert_eq!(k[i], k[i - 1].wrapping_add(k[i - 1].rotate_left(3)));
        }
    }

    #[test]
    fn synthetic_mask_round_trips_with_the_unmasked_tail_fallback() {
        let (b, plain) = synthetic(6, 0x1234_5678, 1500, 0);
        let h = parse_header(&b).unwrap();
        assert_eq!(
            (h.rate, h.channels, h.samples, h.loop_start, h.track),
            (44100, 2, 6144, Some(1500), 900)
        );
        let (_, u) = unmask(&b).unwrap();
        assert_eq!((u.raw_units, u.silent_units), (0, 0));
        assert_eq!(u.frames, plain);
        // Last three frames stored unmasked: recovered raw, per unit.
        let (b, plain) = synthetic(6, 0x0BAD_F00D, u32::MAX, 3);
        let (h, u) = unmask(&b).unwrap();
        assert_eq!(h.loop_start, None);
        assert_eq!((u.raw_units, u.silent_units), (6, 0));
        assert_eq!(u.frames, plain);
        // Masking twice is the identity.
        let mut f = plain[..0x180].to_vec();
        let k = key(77);
        mask_frame(&mut f, &k);
        assert_ne!(f, plain[..0x180]);
        mask_frame(&mut f, &k);
        assert_eq!(f, plain[..0x180]);
    }

    #[test]
    fn an_unrecognised_unit_becomes_silence_and_a_wrong_key_fails() {
        let (mut b, _) = synthetic(200, 99, 2000, 0);
        // Corrupt one unit's id both ways: it is replaced by silence.
        b[HEADER_SIZE + 5 * 0x180 + 0xC0] ^= 0x80;
        let (_, u) = unmask(&b).unwrap();
        assert_eq!(u.silent_units, 1);
        assert_eq!(u.frames[5 * 0x180 + 0xC0..5 * 0x180 + 0x180], SILENT_UNIT);
        // A different seed word (rate kept) leaves nothing recognisable.
        let (mut b, _) = synthetic(200, 99, 2000, 0);
        let a = u32::from_le_bytes(b[0x20..0x24].try_into().unwrap());
        b[0x20..0x24].copy_from_slice(&a.wrapping_sub(1).to_le_bytes());
        b[0x24..0x28].copy_from_slice(&100u32.to_le_bytes());
        assert!(unmask(&b).is_err());
    }

    #[test]
    fn header_rejects_truncation_and_bad_fields() {
        let (good, _) = synthetic(3, 5, 1100, 0);
        assert!(parse_header(&good).is_ok());
        for end in 0..good.len() {
            assert!(parse_header(&good[..end]).is_err());
        }
        for (at, value) in [
            (0, b'X'),
            (0x0C, 0),
            (0x2D, 8),
            (0x2E, 3),
            (0x2F, 1),
            (0x2F, 2),
            (0x28, 0x40),
        ] {
            let mut bad = good.clone();
            bad[at] = value;
            assert!(parse_header(&bad).is_err(), "{at:#x}");
        }
        let mut bad = good.clone();
        bad[0x1C..0x20].copy_from_slice(&3072u32.to_le_bytes());
        assert!(parse_header(&bad).is_err(), "loop at the end");
        let mut bad = good;
        bad[0x18..0x1C].copy_from_slice(&3071u32.to_le_bytes());
        assert!(parse_header(&bad).is_err(), "partial frame");
    }

    #[test]
    fn riff_wraps_the_unmasked_frames_as_atrac3() {
        let (b, plain) = synthetic(4, 3, 1200, 0);
        let (h, _, w) = riff(&b).unwrap();
        assert_eq!(&w[..4], b"RIFF");
        let fmt = &w[20..52];
        assert_eq!(u16::from_le_bytes([fmt[0], fmt[1]]), 0x0270);
        assert_eq!(u16::from_le_bytes([fmt[2], fmt[3]]), 2);
        assert_eq!(u32::from_le_bytes(fmt[4..8].try_into().unwrap()), h.rate);
        assert_eq!(
            u32::from_le_bytes(fmt[8..12].try_into().unwrap()),
            44100 * 0x180 / 1024
        );
        assert_eq!(u16::from_le_bytes([fmt[12], fmt[13]]), 0x180);
        assert_eq!(fmt[18..], crate::sewave_atrac3::EXTRADATA);
        assert_eq!(w[60..], plain[..]);
    }

    #[test]
    fn decoded_pcm_is_checked_against_the_header() {
        let (b, _) = synthetic(4, 3, 1200, 0);
        let h = parse_header(&b).unwrap();
        let tone = |frames: usize| -> Vec<i16> {
            (0..frames * 2)
                .map(|i| ((i / 2) as f64 * 0.05).sin() * 8000.0)
                .map(|v| v as i16)
                .collect()
        };
        let m = check_decoded(&h, tone(4096)).unwrap();
        assert_eq!((m.rate, m.channels, m.loop_start), (44100, 2, Some(1200)));
        assert_eq!(m.samples.len(), 8192);
        assert_eq!(check_decoded(&h, tone(3072)).unwrap().samples.len(), 8192);
        assert_eq!(check_decoded(&h, tone(5120)).unwrap().samples.len(), 8192);
        assert!(check_decoded(&h, tone(3071)).is_err());
        assert!(check_decoded(&h, tone(5121)).is_err());
        assert!(check_decoded(&h, tone(4096)[1..].to_vec()).is_err());
        assert!(check_decoded(&h, vec![0; 8192]).is_err());
        let mut clip = tone(4096);
        for s in clip.iter_mut().take(82) {
            *s = i16::MAX;
        }
        assert!(check_decoded(&h, clip).is_err());
    }

    #[test]
    fn search_order_is_sound_then_sound2_to_sound9() {
        let p = music_paths(178);
        assert_eq!(p[0], "sound/win/music/data/music178.bgw");
        assert_eq!(p[1], "sound2/win/music/data/music178.bgw");
        assert_eq!(p[8], "sound9/win/music/data/music178.bgw");
    }

    /// Owned-data census: every owned v3 track parses and unmasks with no
    /// silent unit; the unmasked-tail tracks need exactly their last three
    /// frames raw. Runs only with FFXI_DATA_DIR.
    #[test]
    fn owned_v3_tracks_unmask() {
        let Ok(root) = std::env::var("FFXI_DATA_DIR") else {
            return;
        };
        let root = std::path::Path::new(&root);
        let mut count = 0;
        for folder in SOUND_FOLDERS {
            let Ok(files) = std::fs::read_dir(root.join(folder).join("win/music/data")) else {
                continue;
            };
            for file in files.flatten() {
                let b = std::fs::read(file.path()).unwrap();
                if version(&b) != Some(VERSION) {
                    continue;
                }
                let name = file.path().display().to_string();
                let (h, u) = unmask(&b).unwrap_or_else(|e| panic!("{name}: {e}"));
                assert_eq!(u.silent_units, 0, "{name}");
                assert_eq!(h.channels, 2, "{name}");
                assert!(matches!(h.rate, 44100 | 48000), "{name}");
                let tail = if matches!(h.track, 69 | 71 | 900) {
                    6
                } else {
                    0
                };
                assert_eq!(u.raw_units, tail, "{name}");
                assert_eq!(h.loop_start.is_none(), tail != 0, "{name}");
                count += 1;
            }
        }
        assert_eq!(count, 81, "owned v3 census");
    }
}
