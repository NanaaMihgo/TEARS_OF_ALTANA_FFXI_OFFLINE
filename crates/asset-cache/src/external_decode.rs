//! Stage S3t: bake-time decoding of ATRAC3 `SeWave` files with the system
//! `ffmpeg` binary, invoked as an external tool only (its source is not
//! used). Only bake paths call this; the runtime reads the PCM16 the bake
//! stored and never starts a process.
//!
//! The payload is unmasked and wrapped in RIFF/WAVE by
//! [`formats::sewave_atrac3`]; the decode is checked against the header
//! (duration, clipping, plausibility), mixed to mono and stored as a
//! format-1 `SeWave` image. When no tool is available the caller keeps the
//! pre-S3t behaviour (the wave is left out).
use formats::{bgw3, sewave_atrac3};
use std::{
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

/// The provenance a decoded wave carries in the cache.
pub const DECODED_NOTE: &str = "decoded by external tool at bake";
/// Overrides the decoder binary; set to an empty value to bake without it.
pub const FFMPEG_ENV: &str = "FFXI_BAKE_FFMPEG";
const DEFAULT_FFMPEG: &str = "/usr/bin/ffmpeg";

/// The decoder binary of this bake, if any: [`FFMPEG_ENV`] when set (empty
/// = none), else `/usr/bin/ffmpeg` when it exists.
pub fn ffmpeg() -> Option<PathBuf> {
    match std::env::var_os(FFMPEG_ENV) {
        Some(v) if v.is_empty() => None,
        Some(v) => Some(PathBuf::from(v)),
        None => Some(PathBuf::from(DEFAULT_FFMPEG)).filter(|p| p.is_file()),
    }
}

/// The decoder for a bake tool that must not lose content silently: an
/// error when [`FFMPEG_ENV`] is unset and `/usr/bin/ffmpeg` is missing, or
/// when it names a file that does not exist. Only an explicitly empty
/// [`FFMPEG_ENV`] bakes without a decoder (`Ok(None)`, the documented
/// opt-out that leaves the ATRAC3 content out).
pub fn require_ffmpeg() -> Result<Option<PathBuf>, String> {
    required(std::env::var_os(FFMPEG_ENV), Path::new(DEFAULT_FFMPEG))
}

fn required(
    setting: Option<std::ffi::OsString>,
    default: &Path,
) -> Result<Option<PathBuf>, String> {
    let tool = match setting {
        Some(v) if v.is_empty() => return Ok(None),
        Some(v) => PathBuf::from(v),
        None => default.to_path_buf(),
    };
    if !tool.is_file() {
        return Err(format!(
            "No external ATRAC3 decoder at {}: install ffmpeg or set {FFMPEG_ENV} to its path \
             ({FFMPEG_ENV} set to an empty value bakes without it and leaves the ATRAC3 content out)",
            tool.display()
        ));
    }
    Ok(Some(tool))
}

/// Run `tool` on a RIFF/WAVE image; interleaved PCM16 out. `Ok(None)` when
/// the tool cannot be started (not found).
fn run(tool: &Path, wav: Vec<u8>, label: &str) -> Result<Option<Vec<i16>>, String> {
    let child = Command::new(tool)
        .args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-f",
            "wav",
            "-i",
            "pipe:0",
            "-f",
            "s16le",
            "-acodec",
            "pcm_s16le",
            "pipe:1",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn();
    let mut child = match child {
        Ok(c) => c,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("external ATRAC3 decoder: {e}")),
    };
    let mut stdin = child.stdin.take().ok_or("external ATRAC3 decoder stdin")?;
    let writer = std::thread::spawn(move || stdin.write_all(&wav));
    let out = child
        .wait_with_output()
        .map_err(|e| format!("external ATRAC3 decoder: {e}"))?;
    writer
        .join()
        .map_err(|_| "external ATRAC3 decoder input thread")?
        .map_err(|e| format!("external ATRAC3 decoder input: {e}"))?;
    if !out.status.success() || !out.stderr.is_empty() || !out.stdout.len().is_multiple_of(2) {
        return Err(format!(
            "external ATRAC3 decoder failed on {label}: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(Some(
        out.stdout
            .as_chunks::<2>()
            .0
            .iter()
            .map(|p| i16::from_le_bytes(*p))
            .collect(),
    ))
}

/// Decode a whole ATRAC3 `SeWave` file with `tool` to a checked mono PCM16
/// `SeWave` image. `Ok(None)` when there is no tool (or it cannot be
/// started); an error when the tool runs but the decode fails its checks.
pub fn decode_atrac3(tool: Option<&Path>, bytes: &[u8]) -> Result<Option<Vec<u8>>, String> {
    let (header, _) = sewave_atrac3::layout(bytes).map_err(|e| e.to_string())?;
    let wav = sewave_atrac3::riff(bytes).map_err(|e| e.to_string())?;
    let Some(tool) = tool else {
        return Ok(None);
    };
    let label = format!("wave {}", header.wave_id);
    let Some(pcm) = run(tool, wav, &label)? else {
        return Ok(None);
    };
    let mono = sewave_atrac3::check_decoded(&header, &pcm).map_err(|e| format!("{label}: {e}"))?;
    sewave_atrac3::pcm16_image(&header, &mono)
        .map(Some)
        .map_err(|e| e.to_string())
}

/// Stage S4d: decode a whole BGW v3 (ATRAC3) music file with `tool` to
/// checked interleaved PCM16 (length = header samples, header loop), and
/// how its units were recovered. `Ok(None)` when there is no tool.
pub fn decode_bgw3(
    tool: Option<&Path>,
    bytes: &[u8],
) -> Result<Option<(formats::bgw::Music, bgw3::Unmasked)>, String> {
    let (header, unmasked, wav) = bgw3::riff(bytes).map_err(|e| e.to_string())?;
    let Some(tool) = tool else {
        return Ok(None);
    };
    let label = format!("music{:03}", header.track);
    let Some(pcm) = run(tool, wav, &label)? else {
        return Ok(None);
    };
    let music = bgw3::check_decoded(&header, pcm).map_err(|e| format!("{label}: {e}"))?;
    Ok(Some((
        music,
        bgw3::Unmasked {
            frames: Vec::new(),
            ..unmasked
        },
    )))
}

/// SHA-256 (FIPS 180-4) of `bytes`, for recording bake sources.
pub fn sha256(bytes: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let mut data = bytes.to_vec();
    data.push(0x80);
    while data.len() % 64 != 56 {
        data.push(0);
    }
    data.extend(((bytes.len() as u64) * 8).to_be_bytes());
    for block in data.as_chunks::<64>().0 {
        let mut w = [0u32; 64];
        for (w, word) in w.iter_mut().zip(block.as_chunks::<4>().0) {
            *w = u32::from_be_bytes(*word);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ (!e & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (x, y) in h.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
            *x = x.wrapping_add(y);
        }
    }
    let mut out = [0u8; 32];
    for (o, x) in out.as_chunks_mut::<4>().0.iter_mut().zip(h) {
        *o = x.to_be_bytes();
    }
    out
}

/// Lower-case hex of a digest.
pub fn hex(digest: &[u8]) -> String {
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_required_decoder_is_never_silently_missing() {
        let missing = Path::new("/nonexistent/ffmpeg");
        let present = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
        assert!(required(None, missing).is_err());
        assert!(required(Some(missing.into()), &present).is_err());
        assert_eq!(required(Some("".into()), missing), Ok(None));
        assert_eq!(required(None, &present), Ok(Some(present.clone())));
        assert_eq!(
            required(Some(present.clone().into()), missing),
            Ok(Some(present))
        );
    }

    #[test]
    fn sha256_matches_the_fips_vectors() {
        assert_eq!(
            hex(&sha256(b"")),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            hex(&sha256(b"abc")),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            hex(&sha256(
                b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"
            )),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
    }

    /// Owned-data proof (FFXI_DATA_DIR and the decoder): a few v3 tracks
    /// decode to exactly their header sample count, with their loop.
    #[test]
    fn owned_bgw3_tracks_decode_to_their_header_length() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let Some(tool) = ffmpeg() else {
            eprintln!("no external ATRAC3 decoder: skipped");
            return;
        };
        let root = Path::new(&root);
        // (path, samples per channel, loop, rate, raw units)
        for (path, samples, loop_start, rate, raw) in [
            (
                "sound/win/music/data/music040.bgw",
                4358144,
                Some(373657),
                44100,
                0,
            ),
            ("sound/win/music/data/music069.bgw", 8329216, None, 48000, 6),
            (
                "sound4/win/music/data/music178.bgw",
                12026880,
                Some(1663),
                44100,
                0,
            ),
        ] {
            let bytes = std::fs::read(root.join(path)).unwrap();
            let (m, u) = decode_bgw3(Some(&tool), &bytes).unwrap().unwrap();
            assert_eq!((m.rate, m.channels), (rate, 2), "{path}");
            assert_eq!(m.samples.len(), 2 * samples, "{path}");
            assert_eq!(m.loop_start, loop_start, "{path}");
            assert_eq!((u.raw_units, u.silent_units), (raw, 0), "{path}");
            let peak = m.samples.iter().map(|s| s.unsigned_abs()).max().unwrap();
            assert!(peak > 4000, "{path} peak {peak}");
        }
    }

    #[test]
    fn no_tool_or_a_missing_binary_keeps_the_wave_out() {
        // A minimal valid format-3 file: the silent first frame, one more.
        let mut b = vec![0u8; formats::sewave::HEADER_SIZE];
        b[..8].copy_from_slice(formats::sewave::SEWAVE_MAGIC);
        let mut data = sewave_atrac3::SILENT_UNIT.to_vec();
        data.extend(sewave_atrac3::SILENT_UNIT);
        for (at, v) in [
            (0x08, (0x30 + data.len()) as u32),
            (0x0C, 3),
            (0x10, 5051),
            (0x14, 2048),
            (0x18, u32::MAX),
            (0x1C, 48000),
            (0x24, 0x30),
        ] {
            b[at..at + 4].copy_from_slice(&v.to_le_bytes());
        }
        b[0x2A] = 1;
        b[0x2B] = 16;
        b.extend(data);
        assert_eq!(decode_atrac3(None, &b), Ok(None));
        let missing = Path::new("/nonexistent/ffxi-no-such-decoder");
        assert_eq!(decode_atrac3(Some(missing), &b), Ok(None));
        // A non-ATRAC3 file is an error even without a tool.
        b[0x0C] = 0;
        assert!(decode_atrac3(None, &b).is_err());
    }

    /// Owned-data proof; runs only with FFXI_DATA_DIR set and the decoder
    /// present: every ATRAC3 emote wave decodes to its header duration.
    #[test]
    fn owned_atrac3_emote_waves_decode_with_plausible_duration() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let Some(tool) = ffmpeg() else {
            eprintln!("no external ATRAC3 decoder: skipped");
            return;
        };
        let root = Path::new(&root);
        // (id, channels, seconds at 48 kHz)
        let expected = [
            (5051, 1, 3.136),
            (35168, 2, 2.453),
            (39162, 1, 2.923),
            (39170, 1, 2.432),
            (41004, 1, 2.219),
            (41005, 1, 1.579),
            (41014, 1, 1.557),
            (41035, 1, 2.176),
            (41057, 1, 46.592),
            (153001, 1, 1.003),
        ];
        assert_eq!(
            expected.map(|e| e.0),
            crate::original_emote::ATRAC3_WAVES,
            "the S3s list"
        );
        for (id, channels, seconds) in expected {
            let bytes = std::fs::read(root.join(formats::sewave::wave_path(id))).unwrap();
            let h = formats::sewave::parse_header(&bytes).unwrap();
            assert_eq!(h.encoding, formats::sewave::Encoding::Atrac3);
            assert_eq!((h.channels, h.rate), (channels, 48000), "{id}");
            let image = decode_atrac3(Some(&tool), &bytes).unwrap().unwrap();
            let m = formats::sewave::decode(&image).unwrap();
            assert_eq!((m.channels, m.rate), (1, 48000));
            assert_eq!(m.samples.len(), h.length as usize, "{id}");
            assert!(
                (m.samples.len() as f64 / 48000.0 - seconds).abs() < 0.001,
                "{id}"
            );
            // Starts in the encoder's silence, then sounds.
            assert!(m.samples[..1024].iter().all(|&s| s == 0), "{id}");
            let peak = m.samples.iter().map(|s| s.unsigned_abs()).max().unwrap();
            assert!(peak > 1000, "{id} peak {peak}");
            // Bake twice: the same bytes.
            assert_eq!(decode_atrac3(Some(&tool), &bytes).unwrap().unwrap(), image);
        }
    }
}
