//! Zone music and its private owned-track cache.
//!
//! The engine is its own server, so it sends the five zone music slots
//! (field day, field night, solo battle, party battle, mount) that a retail
//! server sends at zone-in (SPEC-presentation-2 §3.1). The assignments live
//! in the editable table `zone_music.tsv` (compiled in): the four field and
//! battle slots are LandSandBoat's `zone_settings` columns (see the table's
//! header), the mount slot is the engine's own. The fixed slots follow the
//! spec: death 111, Mog House 126, fishing 129 (136 for the big-fish class).
//!
//! The cache holds every track the table and the fixed slots use, found in
//! the client's search order (`sound/`, `sound2/` … `sound9/`, first file
//! that opens): BGW v0 tracks as their raw owned bytes (decoded at bake as
//! a check), BGW v3 (ATRAC3) tracks as PCM16 decoded at bake by the
//! external tool ([`crate::external_decode`], Stage S4d) with the source
//! sha256 and [`DECODED_NOTE`]. Each entry has a fingerprint so the viewer
//! reads one track at a time without loading the whole file; the runtime
//! never starts a decoder.
use std::{
    collections::BTreeSet,
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
};
use world_core::area::fingerprint;

/// The compiled engine table.
pub const TABLE: &str = include_str!("zone_music.tsv");
pub const DEATH_TRACK: u16 = 111;
pub const MOG_HOUSE_TRACK: u16 = 126;
pub const FISHING_TRACK: u16 = 129;
pub const BIG_FISH_TRACK: u16 = 136;
/// What the mount slot plays on a chocobo (LandSandBoat names it to every
/// client that enters an area). No area's row names it, so it is baked with
/// the event music.
pub const CHOCOBO_TRACK: u16 = 212;
pub const FIXED_TRACKS: [u16; 4] = [DEATH_TRACK, MOG_HOUSE_TRACK, FISHING_TRACK, BIG_FISH_TRACK];
/// Owned install folders in the client's search order.
pub const SOUND_FOLDERS: [&str; 9] = formats::bgw3::SOUND_FOLDERS;
/// Bound of one owned BGW source file.
pub const MAX_SOURCE: usize = 32 * 1024 * 1024;
/// Bound of one decoded entry: its header plus 64 Mi PCM16 samples (the
/// `formats::bgw::validate_pcm` bound; the longest owned v3 track is
/// about 63 MB of stereo PCM16).
pub const MAX_ENTRY: usize = DECODED_HEADER + 128 * 1024 * 1024;
pub const MAX_TRACKS: usize = 256;
pub const MAX_BYTES: u64 = 2 * 1024 * 1024 * 1024;
pub use crate::external_decode::DECODED_NOTE;
const VERSION: u32 = 2;
const MAGIC: &[u8; 8] = b"FFXIZMUS";
/// Magic of a decoded (PCM16) entry.
const PCM_MAGIC: &[u8; 8] = b"FFXIZPCM";
/// Decoded entry header: magic, track u16, channels u16, rate u32,
/// samples per channel u32, loop u32 (`u32::MAX` = none), source bytes u32,
/// source sha256, the 32-byte [`DECODED_NOTE`]; then interleaved PCM16 LE.
pub const DECODED_HEADER: usize = 8 + 2 + 2 + 4 + 4 + 4 + 4 + 32 + 32;

fn rules() -> u64 {
    fingerprint(
        b"engine-zone-music-v2:client-search-order:raw-owned-bgw-v0:bgw-v3-pcm16-decoded-by-external-tool-at-bake:per-track-fingerprint",
    )
}

/// Where a decoded entry came from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Provenance {
    pub note: String,
    pub source_bytes: u32,
    pub source_sha256: [u8; 32],
}

/// A decoded-entry image of a checked v3 decode.
pub fn decoded_entry(
    track: u16,
    music: &formats::bgw::Music,
    source: &[u8],
) -> Result<Vec<u8>, String> {
    music.validate().map_err(|e| e.to_string())?;
    let samples = music.samples.len() / music.channels as usize;
    if DECODED_HEADER + 2 * music.samples.len() > MAX_ENTRY || source.len() > MAX_SOURCE {
        return Err(format!("music{track:03}: decoded entry exceeds its bound"));
    }
    let mut b = Vec::with_capacity(DECODED_HEADER + 2 * music.samples.len());
    b.extend(PCM_MAGIC);
    b.extend(track.to_le_bytes());
    b.extend(music.channels.to_le_bytes());
    b.extend(music.rate.to_le_bytes());
    b.extend((samples as u32).to_le_bytes());
    b.extend(
        music
            .loop_start
            .map_or(u32::MAX, |l| l as u32)
            .to_le_bytes(),
    );
    b.extend((source.len() as u32).to_le_bytes());
    b.extend(crate::external_decode::sha256(source));
    b.extend(DECODED_NOTE.as_bytes());
    for s in &music.samples {
        b.extend(s.to_le_bytes());
    }
    Ok(b)
}

fn parse_decoded(b: &[u8]) -> Result<(u16, Provenance, formats::bgw::Music), String> {
    let bad = || "invalid decoded zone music entry".to_string();
    if b.len() < DECODED_HEADER || b[..8] != *PCM_MAGIC || b.len() > MAX_ENTRY {
        return Err(bad());
    }
    let u16_at = |at: usize| u16::from_le_bytes([b[at], b[at + 1]]);
    let u32_at = |at: usize| u32::from_le_bytes(b[at..at + 4].try_into().unwrap());
    let (track, channels, rate, samples) = (u16_at(8), u16_at(10), u32_at(12), u32_at(16));
    let loop_start = match u32_at(20) {
        u32::MAX => None,
        l => Some(l as usize),
    };
    if b[60..92] != *DECODED_NOTE.as_bytes()
        || channels == 0
        || (samples as usize).checked_mul(channels as usize * 2) != Some(b.len() - DECODED_HEADER)
    {
        return Err(bad());
    }
    let pcm: Vec<i16> = b[DECODED_HEADER..]
        .as_chunks::<2>()
        .0
        .iter()
        .map(|p| i16::from_le_bytes(*p))
        .collect();
    formats::bgw::validate_pcm(rate, channels, loop_start, pcm.len()).map_err(|e| e.to_string())?;
    Ok((
        track,
        Provenance {
            note: DECODED_NOTE.into(),
            source_bytes: u32_at(24),
            source_sha256: b[28..60].try_into().unwrap(),
        },
        formats::bgw::Music {
            rate,
            channels,
            loop_start,
            samples: pcm,
        },
    ))
}

/// Decode one cache entry (raw v0 BGW or a decoded entry).
pub fn decode_entry(b: &[u8]) -> Result<formats::bgw::Music, String> {
    if b.starts_with(PCM_MAGIC) {
        parse_decoded(b).map(|(_, _, m)| m)
    } else {
        formats::bgw::decode(b).map_err(|e| e.to_string())
    }
}

/// One area's five zone slots.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub area: String,
    /// Field day, field night, solo battle, party battle, mount (0 = none).
    pub slots: [u16; 5],
    pub confidence: String,
    pub reason: String,
}
impl Row {
    /// The eight director slot ids: the five zone slots, then death, Mog
    /// House and fishing.
    pub fn director_ids(&self) -> [u16; 8] {
        let s = self.slots;
        [
            s[0],
            s[1],
            s[2],
            s[3],
            s[4],
            DEATH_TRACK,
            MOG_HOUSE_TRACK,
            FISHING_TRACK,
        ]
    }
}

/// Parse a zone music table (comments `#`, blank lines ignored).
pub fn parse(text: &str) -> Result<Vec<Row>, String> {
    let mut rows: Vec<Row> = Vec::new();
    for (n, line) in text.lines().enumerate() {
        if line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        let bad = |what: &str| format!("zone music table line {}: {what}", n + 1);
        let f: Vec<&str> = line.split('\t').collect();
        if f.len() != 8 {
            return Err(bad("expected 8 tab-separated columns"));
        }
        let mut slots = [0u16; 5];
        for (slot, text) in slots.iter_mut().zip(&f[1..6]) {
            *slot = text.trim().parse().map_err(|_| bad("track id"))?;
            if *slot > 999 {
                return Err(bad("track id above 999"));
            }
        }
        if !matches!(f[6], "high" | "med" | "low") {
            return Err(bad("confidence must be high, med or low"));
        }
        let area = f[0].trim();
        if area.is_empty() || rows.iter().any(|r| r.area == area) {
            return Err(bad("empty or duplicate area"));
        }
        rows.push(Row {
            area: area.into(),
            slots,
            confidence: f[6].into(),
            reason: f[7].into(),
        });
    }
    if rows.is_empty() {
        return Err("zone music table has no rows".into());
    }
    Ok(rows)
}

/// The compiled table.
pub fn table() -> Vec<Row> {
    parse(TABLE).expect("the compiled zone music table parses")
}

/// Every track the rows and the fixed slots use.
pub fn tracks(rows: &[Row]) -> BTreeSet<u16> {
    rows.iter()
        .flat_map(|r| r.slots)
        .chain(FIXED_TRACKS)
        .filter(|t| *t != 0)
        .collect()
}

/// The owned file of `track` the client would play: the first of
/// [`formats::bgw3::music_paths`] that opens.
pub fn find_source(root: &Path, track: u16) -> Option<PathBuf> {
    formats::bgw3::music_paths(track)
        .into_iter()
        .map(|p| root.join(p))
        .find(|p| File::open(p).is_ok())
}

fn read_bounded(path: &Path) -> Result<Vec<u8>, String> {
    let mut b = Vec::new();
    File::open(path)
        .map_err(|e| format!("{}: {e}", path.display()))?
        .take(MAX_SOURCE as u64 + 1)
        .read_to_end(&mut b)
        .map_err(|e| e.to_string())?;
    if b.len() > MAX_SOURCE {
        return Err(format!("{} exceeds the BGW bound", path.display()));
    }
    Ok(b)
}

/// The cache entries of `tracks` from the owned install with this bake's
/// decoder ([`crate::external_decode::ffmpeg`]); v3 tracks are left out
/// (logged) when there is none.
pub fn collect(root: &Path, tracks: &BTreeSet<u16>) -> Result<Vec<(u16, Vec<u8>)>, String> {
    let tool = crate::external_decode::ffmpeg();
    let (streams, left_out) = collect_with(root, tracks, tool.as_deref())?;
    if !left_out.is_empty() {
        log::warn!("no external ATRAC3 decoder: BGW v3 tracks {left_out:?} left out");
    }
    Ok(streams)
}

/// One cache entry: the track and its stored bytes.
pub type Stream = (u16, Vec<u8>);

/// The cache entries of `tracks` and the v3 tracks left out for want of
/// `tool`: v0 as raw bytes (decoded once as a check), v3 decoded by `tool`
/// and checked against its header.
pub fn collect_with(
    root: &Path,
    tracks: &BTreeSet<u16>,
    tool: Option<&Path>,
) -> Result<(Vec<Stream>, Vec<u16>), String> {
    let mut streams = Vec::new();
    let mut left_out = Vec::new();
    for &track in tracks {
        let path =
            find_source(root, track).ok_or_else(|| format!("no owned music{track:03}.bgw"))?;
        let bytes = read_bounded(&path)?;
        let label = format!("{}", path.display());
        match formats::bgw3::version(&bytes) {
            Some(0) => {
                formats::bgw::decode(&bytes).map_err(|e| format!("{label}: {e}"))?;
                streams.push((track, bytes));
            }
            Some(formats::bgw3::VERSION) => {
                match crate::external_decode::decode_bgw3(tool, &bytes)
                    .map_err(|e| format!("{label}: {e}"))?
                {
                    Some((music, _)) => {
                        streams.push((track, decoded_entry(track, &music, &bytes)?))
                    }
                    None => left_out.push(track),
                }
            }
            _ => return Err(format!("{label}: not a BGW v0/v3 music stream")),
        }
    }
    Ok((streams, left_out))
}

/// The highest `musicNNN.bgw` number the client's three-digit name holds.
pub const LAST_TRACK: u16 = 999;

/// The cache entries of every owned track that is not in `listed`, and the
/// tracks left out with the reason: a file that does not decode, a v3 track
/// with no `tool`, or one that would take the cache past its bounds. Events
/// name any track by number, so one bad file must not lose the others.
pub fn collect_rest(
    root: &Path,
    listed: &BTreeSet<u16>,
    tool: Option<&Path>,
) -> (Vec<Stream>, Vec<(u16, String)>) {
    let (mut streams, mut skipped, mut bytes) = (Vec::new(), Vec::new(), 0u64);
    for track in (1..=LAST_TRACK).filter(|t| !listed.contains(t)) {
        if find_source(root, track).is_none() {
            continue;
        }
        match collect_with(root, &BTreeSet::from([track]), tool) {
            Ok((mut one, _)) if one.len() == 1 => {
                let size = one[0].1.len() as u64;
                if streams.len() == MAX_TRACKS || bytes + size > MAX_BYTES - (1 << 20) {
                    skipped.push((track, "the cache is full".to_string()));
                } else {
                    bytes += size;
                    streams.append(&mut one);
                }
            }
            Ok(_) => skipped.push((track, "no external ATRAC3 decoder".to_string())),
            Err(error) => skipped.push((track, error)),
        }
    }
    (streams, skipped)
}

fn entry_ok(track: u16, s: &[u8]) -> bool {
    if s.starts_with(PCM_MAGIC) {
        s.len() >= DECODED_HEADER
            && s.len() <= MAX_ENTRY
            && u16::from_le_bytes([s[8], s[9]]) == track
    } else {
        s.len() >= 48 && s.len() <= MAX_SOURCE && s[..12] == *b"BGMStream\0\0\0"
    }
}

fn header_len(count: usize) -> usize {
    8 + 4 + 8 + 4 + count * (2 + 8 + 4 + 8) + 8
}

/// Encode the cache: header, index (track, offset, length, fingerprint),
/// header fingerprint, then the raw streams.
pub fn encode(streams: &[(u16, Vec<u8>)]) -> Result<Vec<u8>, String> {
    if streams.is_empty()
        || streams.len() > MAX_TRACKS
        || streams.windows(2).any(|p| p[0].0 >= p[1].0)
        || streams.iter().any(|(track, s)| !entry_ok(*track, s))
    {
        return Err("Invalid zone music streams.".into());
    }
    let mut b = Vec::new();
    b.extend(MAGIC);
    b.extend(VERSION.to_le_bytes());
    b.extend(rules().to_le_bytes());
    b.extend((streams.len() as u32).to_le_bytes());
    let mut offset = header_len(streams.len()) as u64;
    for (track, s) in streams {
        b.extend(track.to_le_bytes());
        b.extend(offset.to_le_bytes());
        b.extend((s.len() as u32).to_le_bytes());
        b.extend(fingerprint(s).to_le_bytes());
        offset += s.len() as u64;
    }
    b.extend(fingerprint(&b).to_le_bytes());
    for (_, s) in streams {
        b.extend(s);
    }
    if b.len() as u64 > MAX_BYTES {
        return Err("Zone music cache exceeds its size bound.".into());
    }
    Ok(b)
}

pub fn write(path: &Path, streams: &[(u16, Vec<u8>)]) -> Result<(), String> {
    crate::area::write_payload(path, &encode(streams)?)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Entry {
    track: u16,
    offset: u64,
    len: u32,
    sum: u64,
}

/// An opened cache: the checked index; each track is read and checked on
/// demand.
#[derive(Debug)]
pub struct ZoneMusic {
    path: PathBuf,
    entries: Vec<Entry>,
}
impl ZoneMusic {
    pub fn open(path: &Path) -> Result<Self, String> {
        let bad = || "Invalid zone music cache header/rules/index.".to_string();
        let mut file = File::open(path).map_err(|e| format!("Open zone music cache: {e}"))?;
        let size = file.metadata().map_err(|e| e.to_string())?.len();
        if size > MAX_BYTES {
            return Err(bad());
        }
        let mut head = [0u8; 24];
        file.read_exact(&mut head).map_err(|_| bad())?;
        let count = u32::from_le_bytes(head[20..24].try_into().unwrap()) as usize;
        if head[..8] != *MAGIC
            || head[8..12] != VERSION.to_le_bytes()
            || head[12..20] != rules().to_le_bytes()
            || count == 0
            || count > MAX_TRACKS
        {
            return Err(bad());
        }
        let mut header = head.to_vec();
        header.resize(header_len(count), 0);
        file.read_exact(&mut header[24..]).map_err(|_| bad())?;
        let (body, sum) = header.split_at(header.len() - 8);
        if fingerprint(body).to_le_bytes() != sum {
            return Err(bad());
        }
        let mut entries = Vec::with_capacity(count);
        let mut expected = header.len() as u64;
        for i in 0..count {
            let e = &body[24 + i * 22..24 + (i + 1) * 22];
            let entry = Entry {
                track: u16::from_le_bytes([e[0], e[1]]),
                offset: u64::from_le_bytes(e[2..10].try_into().unwrap()),
                len: u32::from_le_bytes(e[10..14].try_into().unwrap()),
                sum: u64::from_le_bytes(e[14..22].try_into().unwrap()),
            };
            if entry.offset != expected
                || entry.len as usize > MAX_ENTRY
                || entries
                    .last()
                    .is_some_and(|l: &Entry| l.track >= entry.track)
            {
                return Err(bad());
            }
            expected += u64::from(entry.len);
            entries.push(entry);
        }
        if expected != size {
            return Err(bad());
        }
        Ok(Self {
            path: path.into(),
            entries,
        })
    }
    pub fn tracks(&self) -> impl Iterator<Item = u16> + '_ {
        self.entries.iter().map(|e| e.track)
    }
    pub fn contains(&self, track: u16) -> bool {
        self.entries.iter().any(|e| e.track == track)
    }
    /// The raw stream of `track`, checked against its fingerprint.
    pub fn stream(&self, track: u16) -> Result<Vec<u8>, String> {
        let entry = self
            .entries
            .iter()
            .find(|e| e.track == track)
            .ok_or_else(|| format!("track {track} is not in the zone music cache"))?;
        let mut file = File::open(&self.path).map_err(|e| e.to_string())?;
        file.seek(SeekFrom::Start(entry.offset))
            .map_err(|e| e.to_string())?;
        let mut b = vec![0; entry.len as usize];
        file.read_exact(&mut b).map_err(|e| e.to_string())?;
        if fingerprint(&b) != entry.sum {
            return Err(format!("zone music track {track} fails its checksum"));
        }
        Ok(b)
    }
    /// The decoded PCM of `track`.
    pub fn decode(&self, track: u16) -> Result<formats::bgw::Music, String> {
        let b = self.stream(track)?;
        if b.starts_with(PCM_MAGIC) {
            let (stored, _, music) = parse_decoded(&b)?;
            if stored != track {
                return Err(format!("zone music entry {track} names track {stored}"));
            }
            return Ok(music);
        }
        decode_entry(&b)
    }
    /// The bake provenance of a decoded (v3) track; `None` for raw v0.
    pub fn provenance(&self, track: u16) -> Result<Option<Provenance>, String> {
        let b = self.stream(track)?;
        if !b.starts_with(PCM_MAGIC) {
            return Ok(None);
        }
        parse_decoded(&b).map(|(_, p, _)| Some(p))
    }
    /// Bytes of the cache entry of `track`.
    pub fn entry_len(&self, track: u16) -> Option<u32> {
        self.entries
            .iter()
            .find(|e| e.track == track)
            .map(|e| e.len)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_compiled_table_covers_every_slot_with_owned_ids() {
        let rows = table();
        assert!(rows.len() >= 142);
        let ronfaure = rows.iter().find(|r| r.area == "West Ronfaure").unwrap();
        assert_eq!(
            ronfaure.director_ids(),
            [109, 109, 101, 103, 0, 111, 126, 129]
        );
        // LandSandBoat's rows: a town keeps its own theme in battle, and a
        // field without music is silent until a fight.
        let town = rows.iter().find(|r| r.area == "Bastok Markets").unwrap();
        assert_eq!(town.slots, [152, 152, 152, 152, 0]);
        let dunes = rows.iter().find(|r| r.area == "Valkurm Dunes").unwrap();
        assert_eq!(dunes.slots, [0, 0, 101, 103, 0]);
        for r in &rows {
            assert_eq!(r.confidence, "high", "{}", r.area);
            assert!(r.reason.starts_with("LandSandBoat zone_settings, zone "));
        }
        let used = tracks(&rows);
        assert!(used.is_superset(&FIXED_TRACKS.into_iter().collect()));
        assert!(!used.contains(&0));
    }

    #[test]
    fn the_table_parser_rejects_malformed_rows() {
        let ok = "A\t1\t2\t3\t4\t0\tlow\twhy\n";
        assert_eq!(parse(ok).unwrap()[0].slots, [1, 2, 3, 4, 0]);
        for bad in [
            "A\t1\t2\t3\t4\t0\tlow\n",
            "A\tx\t2\t3\t4\t0\tlow\twhy\n",
            "A\t1\t2\t3\t4\t0\tmaybe\twhy\n",
            "A\t1000\t2\t3\t4\t0\tlow\twhy\n",
            "# only a comment\n",
        ] {
            assert!(parse(bad).is_err(), "{bad:?}");
        }
        assert!(parse(&format!("{ok}{ok}")).is_err(), "duplicate area");
    }

    #[test]
    fn the_cache_round_trips_and_rejects_tampering() {
        let stream = |n: u8| {
            let mut s = b"BGMStream\0\0\0".to_vec();
            s.resize(48 + n as usize, n);
            s
        };
        let streams = vec![(101, stream(1)), (111, stream(2))];
        let bytes = encode(&streams).unwrap();
        let dir = std::env::temp_dir().join(format!("zone-music-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("zone.music");
        std::fs::write(&path, &bytes).unwrap();
        let cache = ZoneMusic::open(&path).unwrap();
        assert_eq!(cache.tracks().collect::<Vec<_>>(), [101, 111]);
        assert_eq!(cache.stream(111).unwrap(), stream(2));
        assert!(cache.stream(112).is_err());
        let mut tampered = bytes.clone();
        *tampered.last_mut().unwrap() ^= 1;
        std::fs::write(&path, &tampered).unwrap();
        assert!(ZoneMusic::open(&path).unwrap().stream(111).is_err());
        tampered = bytes.clone();
        tampered[30] ^= 1;
        std::fs::write(&path, &tampered).unwrap();
        assert!(ZoneMusic::open(&path).is_err());
        std::fs::write(&path, &bytes[..bytes.len() - 1]).unwrap();
        assert!(ZoneMusic::open(&path).is_err());
        assert!(
            encode(&[(111, stream(1)), (101, stream(2))]).is_err(),
            "unsorted"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn decoded_entries_round_trip_with_their_provenance() {
        let music = formats::bgw::Music {
            rate: 44100,
            channels: 2,
            loop_start: Some(3),
            samples: (0..16).map(|i| i * 100 - 700).collect(),
        };
        let source = b"BGMStream\0\0\0source".to_vec();
        let entry = decoded_entry(178, &music, &source).unwrap();
        assert_eq!(entry.len(), DECODED_HEADER + 32);
        assert_eq!(decode_entry(&entry).unwrap(), music);
        let v0 = {
            let mut s = b"BGMStream\0\0\0".to_vec();
            s.resize(60, 0);
            s
        };
        let bytes = encode(&[(101, v0.clone()), (178, entry.clone())]).unwrap();
        assert!(encode(&[(101, v0), (177, entry.clone())]).is_err(), "track");
        let dir = std::env::temp_dir().join(format!("zone-music-pcm-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("zone.music");
        std::fs::write(&path, &bytes).unwrap();
        let cache = ZoneMusic::open(&path).unwrap();
        assert_eq!(cache.decode(178).unwrap(), music);
        let p = cache.provenance(178).unwrap().unwrap();
        assert_eq!(p.note, "decoded by external tool at bake");
        assert_eq!(p.source_bytes as usize, source.len());
        assert_eq!(p.source_sha256, crate::external_decode::sha256(&source));
        assert_eq!(cache.provenance(101).unwrap(), None);
        // A truncated or retagged entry is refused.
        assert!(decode_entry(&entry[..entry.len() - 2]).is_err());
        let mut bad = entry.clone();
        bad[60] ^= 1;
        assert!(decode_entry(&bad).is_err(), "note");
        let mut bad = entry;
        bad[20..24].copy_from_slice(&8u32.to_le_bytes());
        assert!(decode_entry(&bad).is_err(), "loop at the end");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Owned data: every table track is found in the client's search order;
    /// with the decoder, a v3 track the table uses bakes and reads back.
    #[test]
    fn every_table_track_is_owned_and_v3_tracks_bake() {
        let Ok(root) = owned_tests::reference_var() else {
            return;
        };
        let root = Path::new(&root);
        let mut v3 = Vec::new();
        for track in tracks(&table()) {
            let path = find_source(root, track).unwrap_or_else(|| panic!("music{track:03}"));
            let b = std::fs::read(&path).unwrap();
            match formats::bgw3::version(&b) {
                Some(0) => {}
                Some(3) => v3.push(track),
                v => panic!("{}: version {v:?}", path.display()),
            }
        }
        assert!(v3.contains(&178) && v3.contains(&138), "{v3:?}");
        // Client order: music181 is the sound2 v0 file, not sound5's v3.
        let p = find_source(root, 181).unwrap();
        assert!(p.ends_with("sound2/win/music/data/music181.bgw"), "{p:?}");
        let Some(tool) = crate::external_decode::ffmpeg() else {
            return;
        };
        let (streams, left_out) =
            collect_with(root, &[139u16].into_iter().collect(), Some(&tool)).unwrap();
        assert!(left_out.is_empty());
        let music = decode_entry(&streams[0].1).unwrap();
        assert_eq!((music.rate, music.channels), (44100, 2));
        assert_eq!(music.samples.len() / 2 % 1024, 0);
        let (none, left_out) = collect_with(root, &[139u16].into_iter().collect(), None).unwrap();
        assert!(none.is_empty());
        assert_eq!(left_out, [139]);
    }
}
