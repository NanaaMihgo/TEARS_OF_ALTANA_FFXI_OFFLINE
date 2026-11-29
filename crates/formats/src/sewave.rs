//! Sound effects of the character-creation preview: `SeSep` bank chunks and
//! the `SeWave` (`.spw`) files they name.
//!
//! A type-0x3D bank chunk whose payload starts with `SeSep` holds no audio:
//! payload word 2 (offset 8) is a wave ID, and the rest of the payload is
//! not used on PC. The wave lives at `sound/win/se/se%03u/se%06u.spw` with
//! `(id / 1000, id)`. Other type-0x3D payloads are wave images themselves.
//!
//! `SeWave` header (0x30 bytes, little-endian): `SeWave\0\0`, file size,
//! format (0 = 4-bit ADPCM, 1 = PCM16, 3 = ATRAC3), wave ID, length (ADPCM:
//! blocks per channel; PCM: sample frames), loop start in the same unit
//! (−1 = none), two words whose sum modulo 2³¹ is the sample rate, data
//! offset (0x30), volume index, flags, channels, bits per output sample (16),
//! samples per ADPCM block (16), three zero bytes.
//!
//! ADPCM blocks are one header byte (low nibble shift 0–12, high nibble
//! filter 0–4) plus `samples / 2` data bytes, low nibble first; channels
//! alternate block by block. Each nibble is a signed 4-bit value placed in
//! the top of a 16-bit word, shifted right by the block shift, and added to
//! `(c1·s₁ + c2·s₂) >> 6` over the channel's previous two outputs. The
//! output keeps the low 16 bits (no clamping).
use crate::bgw::{validate_pcm, Music};
use crate::{FormatError, FormatResult};

pub const SESEP_MAGIC: &[u8; 5] = b"SeSep";
pub const SEWAVE_MAGIC: &[u8; 8] = b"SeWave\0\0";
pub const HEADER_SIZE: usize = 0x30;
/// Every SeWave file accepted here stays below this.
pub const MAX_FILE: usize = 16 * 1024 * 1024;
/// Predictor coefficients `(c1, c2)` in units of 1/64.
pub const FILTERS: [(i32, i32); 5] = [(0, 0), (60, 0), (115, -52), (98, -55), (122, -60)];

fn invalid(msg: &'static str) -> FormatError {
    FormatError::InvalidAudio(msg)
}

fn word(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(b[at..at + 4].try_into().unwrap())
}

/// Wave ID of a `SeSep` chunk payload (the bytes after the 16-byte chunk
/// header). `None` when the payload is not a `SeSep` reference.
pub fn sesep_wave_id(payload: &[u8]) -> FormatResult<Option<u32>> {
    if !payload.starts_with(SESEP_MAGIC) {
        return Ok(None);
    }
    if payload.len() < 0x10 {
        return Err(invalid("short SeSep payload"));
    }
    Ok(Some(word(payload, 8)))
}

/// Install-relative path of a wave, e.g. 24001 → `sound/win/se/se024/se024001.spw`.
pub fn wave_path(id: u32) -> String {
    format!("sound/win/se/se{:03}/se{:06}.spw", id / 1000, id)
}

/// Sample encoding of a SeWave file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Encoding {
    Adpcm,
    Pcm16,
    Atrac3,
    Other(u32),
}

impl Encoding {
    pub fn from_word(w: u32) -> Self {
        match w {
            0 => Self::Adpcm,
            1 => Self::Pcm16,
            3 => Self::Atrac3,
            o => Self::Other(o),
        }
    }
}

/// A parsed SeWave header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Header {
    pub size: u32,
    pub encoding: Encoding,
    pub wave_id: u32,
    /// ADPCM: blocks per channel; PCM: sample frames.
    pub length: u32,
    /// Loop start in the unit of `length`.
    pub loop_start: Option<u32>,
    /// `(w1C + w20) mod 2³¹`.
    pub rate: u32,
    pub data_offset: u32,
    pub volume_index: u8,
    pub flags: u8,
    pub channels: u8,
    pub bits: u8,
    pub block_samples: u8,
}

impl Header {
    /// Sample frames per channel.
    pub fn frames(&self) -> Option<usize> {
        match self.encoding {
            Encoding::Adpcm => (self.length as usize).checked_mul(self.block_samples as usize),
            Encoding::Pcm16 => Some(self.length as usize),
            _ => None,
        }
    }
}

/// Parse and check the header of a whole SeWave file.
pub fn parse_header(b: &[u8]) -> FormatResult<Header> {
    if b.len() < HEADER_SIZE {
        return Err(invalid("short SeWave header"));
    }
    if &b[..8] != SEWAVE_MAGIC {
        return Err(FormatError::BadMagic {
            expected: "SeWave".into(),
            found: format!("{:02x?}", &b[..8]),
        });
    }
    let loop_word = word(b, 0x18) as i32;
    let h = Header {
        size: word(b, 0x08),
        encoding: Encoding::from_word(word(b, 0x0C)),
        wave_id: word(b, 0x10),
        length: word(b, 0x14),
        loop_start: match loop_word {
            -1 => None,
            l if l >= 0 => Some(l as u32),
            _ => return Err(invalid("SeWave loop start")),
        },
        rate: word(b, 0x1C).wrapping_add(word(b, 0x20)) & 0x7FFF_FFFF,
        data_offset: word(b, 0x24),
        volume_index: b[0x28],
        flags: b[0x29],
        channels: b[0x2A],
        bits: b[0x2B],
        block_samples: b[0x2C],
    };
    if h.size as usize != b.len() || b.len() > MAX_FILE || h.data_offset as usize != HEADER_SIZE {
        return Err(invalid("SeWave size/data offset"));
    }
    if !(1..=2).contains(&h.channels) || h.bits != 16 || !(8000..=96000).contains(&h.rate) {
        return Err(invalid("SeWave channels/bits/rate"));
    }
    if h.loop_start.is_some_and(|l| l >= h.length) {
        return Err(invalid("SeWave loop start outside the wave"));
    }
    Ok(h)
}

/// Decode a whole SeWave file to interleaved PCM16. ATRAC3 and unknown
/// encodings are rejected (Stage S3t: a bake may decode ATRAC3 with an
/// external tool through [`crate::sewave_atrac3`]).
pub fn decode(b: &[u8]) -> FormatResult<Music> {
    let h = parse_header(b)?;
    let ch = h.channels as usize;
    let data = &b[HEADER_SIZE..];
    let frames = h.frames().ok_or(invalid("unsupported SeWave encoding"))?;
    let count = frames
        .checked_mul(ch)
        .filter(|&n| n > 0 && n <= 64 * 1024 * 1024)
        .ok_or(invalid("SeWave sample count"))?;
    let loop_start = match h.encoding {
        Encoding::Adpcm => h.loop_start.map(|l| l as usize * h.block_samples as usize),
        _ => h.loop_start.map(|l| l as usize),
    };
    validate_pcm(h.rate, h.channels as u16, loop_start, count)?;
    let samples = match h.encoding {
        Encoding::Pcm16 => {
            if data.len() != count * 2 {
                return Err(invalid("SeWave PCM payload size"));
            }
            data.as_chunks::<2>()
                .0
                .iter()
                .map(|p| i16::from_le_bytes(*p))
                .collect()
        }
        Encoding::Adpcm => decode_adpcm(data, ch, h.block_samples as usize, h.length as usize)?,
        _ => return Err(invalid("unsupported SeWave encoding")),
    };
    Ok(Music {
        rate: h.rate,
        channels: h.channels as u16,
        loop_start,
        samples,
    })
}

/// Decode `blocks` ADPCM blocks per channel (channels alternate by block).
pub fn decode_adpcm(
    data: &[u8],
    channels: usize,
    block_samples: usize,
    blocks: usize,
) -> FormatResult<Vec<i16>> {
    if block_samples == 0 || !block_samples.is_multiple_of(2) || !(1..=2).contains(&channels) {
        return Err(invalid("SeWave ADPCM block layout"));
    }
    let stride = 1 + block_samples / 2;
    let expected = blocks
        .checked_mul(channels)
        .and_then(|n| n.checked_mul(stride));
    if expected != Some(data.len()) {
        return Err(invalid("SeWave ADPCM payload size"));
    }
    if data
        .chunks_exact(stride)
        .any(|blk| blk[0] >> 4 > 4 || blk[0] & 15 > 12)
    {
        return Err(invalid("SeWave ADPCM filter/shift"));
    }
    let mut out = vec![0i16; blocks * channels * block_samples];
    let mut history = [[0i32; 2]; 2];
    for (i, blk) in data.chunks_exact(stride).enumerate() {
        let (block, c) = (i / channels, i % channels);
        let (c1, c2) = FILTERS[(blk[0] >> 4) as usize];
        let shift = blk[0] & 15;
        for k in 0..block_samples {
            let nibble = (blk[1 + k / 2] >> (4 * (k % 2))) & 15;
            let top = (((nibble as u16) << 12) as i16) as i32;
            let [s1, s2] = history[c];
            let value = (((c1 * s1 + c2 * s2) >> 6) + (top >> shift)) as i16;
            history[c] = [value as i32, s1];
            out[(block * block_samples + k) * channels + c] = value;
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn header(encoding: u32, length: u32, loop_start: i32, channels: u8, data: &[u8]) -> Vec<u8> {
        let mut b = vec![0u8; HEADER_SIZE];
        b[..8].copy_from_slice(SEWAVE_MAGIC);
        let size = (HEADER_SIZE + data.len()) as u32;
        // Rate split across two words: 0x7FFF_0000 + 0x8000_BB80 wraps to 48000.
        for (at, v) in [
            (0x08, size),
            (0x0C, encoding),
            (0x10, 24001),
            (0x14, length),
            (0x18, loop_start as u32),
            (0x1C, 0x7FFF_0000),
            (0x20, 0x8001_BB80),
            (0x24, 0x30),
        ] {
            b[at..at + 4].copy_from_slice(&v.to_le_bytes());
        }
        b[0x2A..0x2D].copy_from_slice(&[channels, 16, 16]);
        b.extend_from_slice(data);
        b
    }

    #[test]
    fn sesep_and_paths() {
        let mut p = b"SeSep  \0".to_vec();
        p.extend(24001u32.to_le_bytes());
        p.extend(40u32.to_le_bytes());
        assert_eq!(sesep_wave_id(&p).unwrap(), Some(24001));
        assert_eq!(sesep_wave_id(b"SeWave\0\0").unwrap(), None);
        assert!(sesep_wave_id(&p[..12]).is_err());
        assert_eq!(wave_path(24001), "sound/win/se/se024/se024001.spw");
        assert_eq!(wave_path(3004), "sound/win/se/se003/se003004.spw");
    }

    #[test]
    fn adpcm_block_nibbles_filters_and_history() {
        // Block 1: shift 12, filter 0, nibbles low-first 1,2,…; block 2:
        // shift 12, filter 1 continues from the previous output.
        let mut data = vec![0x0C, 0x21, 0x43, 0x65, 0x07, 0xF8, 0, 0, 0x80];
        data.extend([0x1C, 0, 0, 0, 0, 0, 0, 0, 0]);
        let b = header(0, 2, -1, 1, &data);
        let m = decode(&b).unwrap();
        assert_eq!((m.rate, m.channels, m.loop_start), (48000, 1, None));
        assert_eq!(&m.samples[..8], &[1, 2, 3, 4, 5, 6, 7, 0]);
        assert_eq!(&m.samples[8..16], &[-8, -1, 0, 0, 0, 0, 0, -8]);
        // Filter 1: (60 · -8) >> 6 = -8 (arithmetic shift floors).
        assert!(m.samples[16..].iter().all(|&s| s == -8));
        // Shift 0 puts the nibble at the top of the word: 1 → 4096.
        let b = header(0, 1, -1, 1, &[0x00, 0x01, 0, 0, 0, 0, 0, 0, 0]);
        assert_eq!(decode(&b).unwrap().samples[0], 4096);
        // Filter 2 over s₁ = 4096, s₂ = 0: 115·4096 >> 6 = 7360, then
        // (115·7360 − 52·4096) >> 6 = 9897.
        let mut d = vec![0x00, 0, 0, 0, 0, 0, 0, 0, 0x10];
        d.extend([0x2C, 0, 0, 0, 0, 0, 0, 0, 0]);
        let m = decode(&header(0, 2, 1, 1, &d)).unwrap();
        assert_eq!(m.loop_start, Some(16));
        assert_eq!(m.samples[15], 4096);
        assert_eq!(&m.samples[16..18], &[7360, 9897]);
    }

    #[test]
    fn stereo_blocks_alternate_and_pcm16() {
        let mut d = vec![0x0C, 0x01, 0, 0, 0, 0, 0, 0, 0];
        d.extend([0x0C, 0x02, 0, 0, 0, 0, 0, 0, 0]);
        let m = decode(&header(0, 1, -1, 2, &d)).unwrap();
        assert_eq!(&m.samples[..4], &[1, 2, 0, 0]);
        assert_eq!(m.samples.len(), 32);
        let pcm = header(1, 3, 1, 1, &[1, 0, 0xFF, 0xFF, 0, 0x80]);
        let m = decode(&pcm).unwrap();
        assert_eq!(m.samples, [1, -1, i16::MIN]);
        assert_eq!(m.loop_start, Some(1));
        assert_eq!(parse_header(&pcm).unwrap().frames(), Some(3));
    }

    #[test]
    fn rejects_atrac3_unknown_and_corruption() {
        let good = header(0, 1, -1, 1, &[0x0C, 1, 0, 0, 0, 0, 0, 0, 0]);
        assert!(decode(&good).is_ok());
        for n in 0..good.len() {
            assert!(decode(&good[..n]).is_err(), "prefix {n}");
        }
        let set = |at: usize, v: u32| {
            let mut b = good.clone();
            b[at..at + 4].copy_from_slice(&v.to_le_bytes());
            b
        };
        assert!(decode(&set(0x0C, 3)).is_err()); // ATRAC3
        assert!(decode(&set(0x0C, 7)).is_err());
        assert!(decode(&set(0x14, 2)).is_err()); // length vs payload
        assert!(decode(&set(0x18, 1)).is_err()); // loop outside
        assert!(decode(&set(0x24, 0x40)).is_err());
        assert!(decode(&set(0x20, 0)).is_err()); // rate out of range
        let mut b = good.clone();
        b[0x30] = 0x5C; // filter 5
        assert!(decode(&b).is_err());
        let mut b = good.clone();
        b[0x30] = 0x0D; // shift 13
        assert!(decode(&b).is_err());
        let mut b = good.clone();
        b[0x2A] = 3;
        assert!(decode(&b).is_err());
        let mut b = good;
        b[0] = b'X';
        assert!(decode(&b).is_err());
    }

    /// Owned-data proof; runs only with FFXI_DATA_DIR set.
    #[test]
    fn owned_hume_m_creation_sounds_decode() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let root = std::path::Path::new(&root);
        let source = crate::dancer::Source::open(root).unwrap();
        let bank = source
            .read(crate::dancer::PreviewIds::new(0).unwrap().sound_bank())
            .unwrap();
        let mut n = 0;
        for c in crate::rom::walk_chunks(&bank).unwrap() {
            if c.declared & 0x7f != 0x3d {
                continue;
            }
            let payload = &bank[c.payload_at()..c.offset + c.region()];
            let id = sesep_wave_id(payload).unwrap().expect("SeSep chunk");
            // Footsteps 3xxx live in se023, the race's own sounds in se024.
            assert!(matches!(id / 1000, 23 | 24), "{id}");
            assert_eq!(c.tag_str()[1..], format!("{:03}", id % 1000));
            let b = std::fs::read(root.join(wave_path(id))).unwrap();
            let h = parse_header(&b).unwrap();
            assert_eq!((h.rate, h.channels, h.wave_id), (48000, 1, id));
            let m = decode(&b).unwrap();
            if c.tag_str() == "4001" {
                let peak = m.samples.iter().map(|s| s.unsigned_abs()).max().unwrap();
                assert_eq!(peak, 10393);
                assert!((m.samples.len() as f32 / 48000.0 - 0.432).abs() < 0.001);
            }
            n += 1;
        }
        assert!(n >= 40, "{n} Hume M creation sounds");
    }
}
