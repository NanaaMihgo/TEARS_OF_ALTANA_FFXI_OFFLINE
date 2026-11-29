//! Front end S2j: the owned character-creation music.
//!
//! The original creation screen plays one BGW track per highlighted race
//! (Hume male 133, Hume female 168, Elvaan male 132, Elvaan female 131,
//! Tarutaru male 167, Tarutaru female 130, Mithra 166, Galka 165) and track
//! 120 on the Nation step. This cache holds those nine owned BGW streams
//! unchanged, each checked to decode, so the viewer never reads the install.
use std::{fs::File, io::Read, path::Path};
use world_core::area::fingerprint;

/// Creation tracks in the order of the owned `chmkrace` rows.
pub const RACE_TRACKS: [u16; 8] = [133, 168, 132, 131, 167, 130, 166, 165];
pub const NATION_TRACK: u16 = 120;
pub const TRACKS: [u16; 9] = [133, 168, 132, 131, 167, 130, 166, 165, NATION_TRACK];
/// Each owned BGW stays below this; the cache below the sum.
pub const MAX_SOURCE: usize = 16 * 1024 * 1024;
pub const MAX_BYTES: usize = 96 * 1024 * 1024;
const VERSION: u32 = 1;
const MAGIC: &[u8; 8] = b"FFXIUIMU";

fn rules() -> u64 {
    fingerprint(
        b"owned-creation-music-v1:bgw-133-168-132-131-167-130-166-165-120:raw-bytes:decode-checked",
    )
}

/// Owned path of one track, relative to the install root.
pub fn source_path(track: u16) -> String {
    format!("sound/win/music/data/music{track:03}.bgw")
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CreationMusic {
    /// Raw owned BGW bytes in [`TRACKS`] order.
    pub streams: Vec<Vec<u8>>,
}

impl CreationMusic {
    pub fn validate(&self) -> Result<(), String> {
        if self.streams.len() != TRACKS.len()
            || self
                .streams
                .iter()
                .any(|s| s.len() < 48 || s.len() > MAX_SOURCE || &s[..12] != b"BGMStream\0\0\0")
        {
            return Err("Invalid creation music streams.".into());
        }
        Ok(())
    }

    /// The raw stream for `track`, if this cache holds it.
    pub fn stream(&self, track: u16) -> Option<&[u8]> {
        let i = TRACKS.iter().position(|t| *t == track)?;
        self.streams.get(i).map(Vec::as_slice)
    }

    pub fn encode(&self) -> Result<Vec<u8>, String> {
        self.validate()?;
        let mut b = Vec::new();
        b.extend(MAGIC);
        b.extend(VERSION.to_le_bytes());
        b.extend(rules().to_le_bytes());
        b.extend((TRACKS.len() as u32).to_le_bytes());
        for (track, s) in TRACKS.iter().zip(&self.streams) {
            b.extend(track.to_le_bytes());
            b.extend((s.len() as u32).to_le_bytes());
            b.extend(s);
        }
        b.extend(fingerprint(&b).to_le_bytes());
        if b.len() > MAX_BYTES {
            return Err("Creation music cache exceeds its size bound.".into());
        }
        Ok(b)
    }

    pub fn decode(b: &[u8]) -> Result<Self, String> {
        let bad = || "Invalid creation music cache extent/header/rules/checksum.".to_string();
        if b.len() > MAX_BYTES || b.len() < 8 {
            return Err(bad());
        }
        let (body, sum) = b.split_at(b.len() - 8);
        if fingerprint(body).to_le_bytes() != sum {
            return Err(bad());
        }
        let mut at = 0;
        let mut take = |n: usize| -> Result<&[u8], String> {
            let end = at + n;
            let v = body.get(at..end).ok_or_else(bad)?;
            at = end;
            Ok(v)
        };
        if take(8)? != MAGIC
            || take(4)? != VERSION.to_le_bytes()
            || take(8)? != rules().to_le_bytes()
            || take(4)? != (TRACKS.len() as u32).to_le_bytes()
        {
            return Err(bad());
        }
        let mut streams = Vec::with_capacity(TRACKS.len());
        for track in TRACKS {
            if take(2)? != track.to_le_bytes() {
                return Err(bad());
            }
            let n = u32::from_le_bytes(take(4)?.try_into().unwrap()) as usize;
            if n > MAX_SOURCE {
                return Err(bad());
            }
            streams.push(take(n)?.to_vec());
        }
        if at != body.len() {
            return Err(bad());
        }
        let music = Self { streams };
        music.validate()?;
        Ok(music)
    }
}

/// Copies the nine owned tracks after proving each one decodes.
pub fn convert(sources: Vec<Vec<u8>>) -> Result<CreationMusic, String> {
    if sources.len() != TRACKS.len() {
        return Err("Creation music needs all nine owned tracks.".into());
    }
    for (track, s) in TRACKS.iter().zip(&sources) {
        formats::bgw::decode(s).map_err(|e| format!("music{track:03}.bgw: {e}"))?;
    }
    let music = CreationMusic { streams: sources };
    music.validate()?;
    Ok(music)
}

pub fn read(path: &Path) -> Result<CreationMusic, String> {
    let mut b = Vec::new();
    File::open(path)
        .map_err(|e| format!("Open creation music cache: {e}"))?
        .take(MAX_BYTES as u64 + 1)
        .read_to_end(&mut b)
        .map_err(|e| format!("Read bounded creation music cache: {e}"))?;
    CreationMusic::decode(&b)
}

pub fn write(path: &Path, music: &CreationMusic) -> Result<(), String> {
    crate::area::write_payload(path, &music.encode()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> CreationMusic {
        CreationMusic {
            streams: TRACKS
                .iter()
                .map(|t| {
                    let mut s = b"BGMStream\0\0\0".to_vec();
                    s.resize(48 + *t as usize, *t as u8);
                    s
                })
                .collect(),
        }
    }

    #[test]
    fn creation_music_cache_round_trips_and_rejects_tampering() {
        let music = fixture();
        let bytes = music.encode().unwrap();
        assert_eq!(CreationMusic::decode(&bytes).unwrap(), music);
        assert_eq!(music.stream(120).unwrap().len(), 168);
        assert!(music.stream(121).is_none());
        for at in [0, 9, 20, 26, bytes.len() / 2, bytes.len() - 1] {
            let mut bad = bytes.clone();
            bad[at] ^= 1;
            assert!(CreationMusic::decode(&bad).is_err(), "byte {at}");
        }
        let mut short = music.clone();
        short.streams.pop();
        assert!(short.encode().is_err());
        let mut wrong = music;
        wrong.streams[3][0] = b'X';
        assert!(wrong.encode().is_err());
        assert!(convert(Vec::new()).is_err());
    }

    #[test]
    fn creation_music_tracks_follow_the_race_rows() {
        assert_eq!(&TRACKS[..8], &RACE_TRACKS);
        assert_eq!(
            source_path(NATION_TRACK),
            "sound/win/music/data/music120.bgw"
        );
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let sources = TRACKS
            .iter()
            .map(|t| std::fs::read(Path::new(&root).join(source_path(*t))).unwrap())
            .collect();
        let music = convert(sources).unwrap();
        assert_eq!(
            CreationMusic::decode(&music.encode().unwrap()).unwrap(),
            music
        );
    }
}
