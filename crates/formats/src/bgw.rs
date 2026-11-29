//! Independently observed owned BGW v0 layout, plus public Sony ADPCM math.
//! See docs/research/provenance.md (2026-10-08 audio entry). V3 (ATRAC3) is
//! rejected here and re-framed for a bake-time decoder by [`crate::bgw3`];
//! header volume is not interpreted here. Loop metadata was checked against
//! black-box decoder output without inspecting its implementation.
use crate::{FormatError, FormatResult};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Music {
    pub rate: u32,
    pub channels: u16,
    pub loop_start: Option<usize>,
    /// Interleaved signed PCM; only source bytes supplied by the caller.
    pub samples: Vec<i16>,
}

/// Validate converted PCM before allocating a cache payload or opening a device.
pub fn validate_pcm(
    rate: u32,
    channels: u16,
    loop_start: Option<usize>,
    count: usize,
) -> FormatResult<()> {
    if !(8000..=96000).contains(&rate)
        || !(1..=2).contains(&channels)
        || count == 0
        || count > 64 * 1024 * 1024
        || !count.is_multiple_of(channels as usize)
        || loop_start.is_some_and(|frame| frame >= count / channels as usize)
    {
        return Err(FormatError::InvalidAudio(
            "invalid converted PCM metadata/count",
        ));
    }
    Ok(())
}
impl Music {
    pub fn validate(&self) -> FormatResult<()> {
        validate_pcm(
            self.rate,
            self.channels,
            self.loop_start,
            self.samples.len(),
        )
    }
}

pub fn decode(bytes: &[u8]) -> FormatResult<Music> {
    let invalid = FormatError::InvalidAudio;
    if bytes.len() < 48 {
        return Err(invalid("short BGW header"));
    }
    if &bytes[..12] != b"BGMStream\0\0\0" {
        return Err(invalid("BGW magic"));
    }
    let word = |at| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
    if word(12) != 0 {
        return Err(FormatError::UnsupportedVersion(word(12)));
    }
    if word(16) as usize != bytes.len() || word(40) != 48 || bytes[45] != 16 {
        return Err(invalid("unsupported BGW layout"));
    }
    let rate = word(32).wrapping_add(word(36));
    let channels = bytes[46] as usize;
    let block_samples = bytes[47] as usize;
    if !(8000..=96000).contains(&rate)
        || !(1..=2).contains(&channels)
        || !matches!(block_samples, 4 | 8 | 16 | 32 | 64 | 128)
    {
        return Err(invalid("invalid BGW rate/channels/block size"));
    }
    let blocks = word(24) as usize;
    let loop_block = word(28);
    let loop_start = if loop_block == u32::MAX {
        None
    } else {
        if loop_block == 0 || loop_block as usize > blocks {
            return Err(invalid("BGW loop block outside stream"));
        }
        Some(
            (loop_block as usize - 1)
                .checked_mul(block_samples)
                .ok_or_else(|| invalid("BGW loop size overflow"))?,
        )
    };
    let stride = 1 + block_samples / 2;
    let encoded = blocks
        .checked_mul(channels)
        .and_then(|n| n.checked_mul(stride));
    let decoded = blocks
        .checked_mul(channels)
        .and_then(|n| n.checked_mul(block_samples));
    let count = decoded
        .filter(|&n| n > 0 && n <= 64 * 1024 * 1024)
        .ok_or_else(|| invalid("BGW PCM exceeds 128 MiB bound"))?;
    if encoded != Some(bytes.len() - 48) {
        return Err(invalid("BGW payload size mismatch"));
    }
    let payload = &bytes[48..];
    if payload
        .chunks_exact(stride)
        .any(|b| b[0] >> 4 > 4 || b[0] & 15 > 12)
    {
        return Err(invalid("BGW ADPCM filter/range"));
    }
    let mut samples = vec![0; count];
    let mut history = [[0i32; 2]; 2];
    // Documented Sony predictor coefficients scaled by 64 (not a retail key table).
    let coefficients = [(0, 0), (60, 0), (115, -52), (98, -55), (122, -60)];
    for (block, encoded) in payload.chunks_exact(stride * channels).enumerate() {
        for channel in 0..channels {
            let input = &encoded[channel * stride..(channel + 1) * stride];
            let (a, b) = coefficients[(input[0] >> 4) as usize];
            let shift = input[0] & 15;
            for index in 0..block_samples {
                let nibble = (input[1 + index / 2] >> (4 * (index % 2))) & 15;
                let signed = ((nibble as i32) << 28) >> 28;
                let [old, older] = history[channel];
                let value = ((signed << 12) >> shift) + ((old * a + older * b) >> 6);
                let value = value.clamp(i16::MIN as i32, i16::MAX as i32);
                history[channel] = [value, old];
                samples[(block * block_samples + index) * channels + channel] = value as i16;
            }
        }
    }
    Ok(Music {
        rate,
        channels: channels as u16,
        loop_start,
        samples,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> Vec<u8> {
        let mut b = vec![0; 60];
        b[..12].copy_from_slice(b"BGMStream\0\0\0");
        for (at, value) in [(16, 60u32), (24, 2), (28, 2), (32, 48000), (40, 48)] {
            b[at..at + 4].copy_from_slice(&value.to_le_bytes());
        }
        b[45..48].copy_from_slice(&[16, 2, 4]);
        b[48..].copy_from_slice(&[12, 0x21, 0xf8, 12, 0x43, 0x65, 0x1c, 0, 0, 12, 0x87, 0xa9]);
        b
    }
    #[test]
    fn channel_interleave_sign_and_predictor_history() {
        let m = decode(&fixture()).unwrap();
        assert_eq!(m.rate, 48000);
        assert_eq!(m.channels, 2);
        assert_eq!(m.loop_start, Some(4));
        // Last left value -1 carries into the next block's filter 1.
        assert_eq!(
            m.samples,
            [1, 3, 2, 4, -8, 5, -1, 6, -1, 7, -1, -8, -1, -7, -1, -6]
        );
    }
    #[test]
    fn rejects_truncation_versions_bad_blocks_and_allocation_attacks() {
        let original = fixture();
        for end in 0..original.len() {
            assert!(decode(&original[..end]).is_err());
        }
        for (at, value) in [
            (12, 3),
            (28, 0),
            (28, 3),
            (45, 0),
            (46, 3),
            (47, 0),
            (48, 0x50),
            (48, 0x0d),
        ] {
            let mut bad = original.clone();
            bad[at] = value;
            assert!(decode(&bad).is_err());
        }
        let mut bad = original;
        bad[24..28].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(decode(&bad).is_err());
    }
    #[test]
    fn converted_pcm_bounds_are_checked_without_allocating_samples() {
        for (rate, channels, start, count) in [
            (7999, 2, None, 4),
            (48000, 0, None, 4),
            (48000, 3, None, 6),
            (48000, 2, None, 0),
            (48000, 2, None, 3),
            (48000, 2, Some(2), 4),
            (48000, 1, None, 64 * 1024 * 1024 + 1),
        ] {
            assert!(validate_pcm(rate, channels, start, count).is_err());
        }
        assert!(validate_pcm(96000, 1, Some(0), 1).is_ok());
        assert!(validate_pcm(8000, 2, None, 2).is_ok());
    }
    #[test]
    fn owned_v0_music_census() {
        let Ok(root) = std::env::var("FFXI_DATA_DIR") else {
            return;
        };
        let root = std::path::Path::new(&root);
        let mut count = 0;
        for directory in [
            "sound", "sound2", "sound3", "sound4", "sound5", "sound6", "sound7", "sound8", "sound9",
        ] {
            let Ok(files) = std::fs::read_dir(root.join(directory).join("win/music/data")) else {
                continue;
            };
            for file in files.flatten() {
                if file.path().extension().is_none_or(|ext| ext != "bgw") {
                    continue;
                }
                let b = std::fs::read(file.path()).unwrap();
                if b.get(12..16) != Some(&[0, 0, 0, 0]) {
                    continue;
                }
                let m = decode(&b).unwrap_or_else(|e| panic!("{}: {e}", file.path().display()));
                assert!(m.samples.iter().any(|s| *s != 0));
                count += 1;
            }
        }
        assert!(count >= 100, "owned census unexpectedly small: {count}");
        eprintln!("decoded {count} owned BGW v0 tracks; v3 skipped explicitly");
    }
}
