//! re916: the owned fishing sounds: the waves the rods' own fishing
//! routines play (`crate::fishing_motions`, [`crate::fishing_motions::Rod::
//! cues_between`]).
//!
//! Evidence (re916 scan, `asset-cache` example `audit_fishing_extras`):
//! every owned rod file (the fishing table plus each rod model, all eight
//! bodies) holds the same seven type-0x3D `SeSep` chunks, and its
//! `fsh0`-`fsh9` routines play them (ops 0x0a / 0xb3, flattened by
//! `original_emote::routine_timeline`): `fsh0` the cast plays `6095`
//! (wave 6095, about tick 60) then `8231` (about 150, as the line lands);
//! `fsh1` the bite and `fsh7`-`fsh9` the fight `8233` at their start;
//! `fsh2` caught `8234`; `fsh3` rod breaks `8236`; `fsh4` line breaks
//! `8232`; `fsh5` a monster `8235`; `fsh6` stop none. Each chunk's wave is
//! the owned `sound/win/se/se%03u/se%06u.spw` ([`formats::sewave`]).
//!
//! ## Cache
//! One private file (`fishing.sfx`): magic, version, rules fingerprint, the
//! wave count, then per wave (id u32, length u32, the owned `.spw` bytes
//! unchanged), then an FNV checksum of everything before it. Every wave of
//! [`WAVES`] appears once, ascending, each checked to decode at bake.
use formats::{bgw::Music, sewave};
use std::{fs::File, io::Read, path::Path};
use world_core::area::fingerprint;

/// Cache file name.
pub const FILE_NAME: &str = "fishing.sfx";
/// The waves the rods' routines play (ascending).
pub const WAVES: [u32; 7] = [6095, 8231, 8232, 8233, 8234, 8235, 8236];
/// Every owned wave stays below this.
pub const MAX_SOURCE: usize = 2 * 1024 * 1024;
/// The cache stays below this.
pub const MAX_BYTES: usize = 8 * 1024 * 1024;
const VERSION: u32 = 1;
const MAGIC: &[u8; 8] = b"FFXIFSFX";

fn rules() -> u64 {
    fingerprint(b"owned-fishing-sounds-v1:rod-routine-sesep-waves:sound-win-se-spw:raw-bytes:decode-checked")
}

/// The owned fishing waves, by ascending id.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FishingSounds {
    pub waves: Vec<(u32, Vec<u8>)>,
}

impl FishingSounds {
    pub fn validate(&self) -> Result<(), String> {
        if self.waves.len() != WAVES.len() {
            return Err("Invalid fishing sound count.".into());
        }
        for ((id, bytes), want) in self.waves.iter().zip(WAVES) {
            let bad = || format!("Invalid fishing sound {id}.");
            if *id != want || bytes.len() > MAX_SOURCE {
                return Err(bad());
            }
            let h = sewave::parse_header(bytes).map_err(|e| format!("{}: {e}", bad()))?;
            if h.wave_id != *id {
                return Err(bad());
            }
        }
        Ok(())
    }
    /// One wave decoded to PCM16.
    pub fn pcm(&self, id: u32) -> Result<Music, String> {
        let (_, bytes) = self
            .waves
            .iter()
            .find(|(w, _)| *w == id)
            .ok_or_else(|| format!("No fishing sound {id}."))?;
        sewave::decode(bytes).map_err(|e| format!("fishing sound {id}: {e}"))
    }
    pub fn encode(&self) -> Result<Vec<u8>, String> {
        self.validate()?;
        let mut b = MAGIC.to_vec();
        b.extend(VERSION.to_le_bytes());
        b.extend(rules().to_le_bytes());
        b.extend((self.waves.len() as u32).to_le_bytes());
        for (id, bytes) in &self.waves {
            b.extend(id.to_le_bytes());
            b.extend((bytes.len() as u32).to_le_bytes());
            b.extend(bytes);
        }
        let sum = fingerprint(&b);
        b.extend(sum.to_le_bytes());
        if b.len() > MAX_BYTES {
            return Err("Fishing sound cache exceeds its bound.".into());
        }
        Ok(b)
    }
    pub fn parse(b: &[u8]) -> Result<Self, String> {
        let bad = || "Invalid fishing sound cache header/rules/checksum.".to_string();
        if b.len() > MAX_BYTES || b.len() < 36 {
            return Err(bad());
        }
        let (body, sum) = b.split_at(b.len() - 8);
        if fingerprint(body).to_le_bytes() != sum {
            return Err(bad());
        }
        let mut at = 0usize;
        let mut take = |n: usize| -> Result<&[u8], String> {
            let s = body.get(at..at + n).ok_or_else(bad)?;
            at += n;
            Ok(s)
        };
        let u32_ = |s: &[u8]| u32::from_le_bytes(s.try_into().unwrap());
        if take(8)? != MAGIC || u32_(take(4)?) != VERSION || take(8)? != rules().to_le_bytes() {
            return Err(bad());
        }
        let n = u32_(take(4)?) as usize;
        if n != WAVES.len() {
            return Err(bad());
        }
        let mut waves = Vec::with_capacity(n);
        for _ in 0..n {
            let id = u32_(take(4)?);
            let len = u32_(take(4)?) as usize;
            if len > MAX_SOURCE {
                return Err(bad());
            }
            waves.push((id, take(len)?.to_vec()));
        }
        if at != body.len() {
            return Err(bad());
        }
        let s = Self { waves };
        s.validate()?;
        Ok(s)
    }
}

/// Bake: the waves the baked rods' routines play, read from the owned
/// install, each checked to decode. Refuses a rod that plays a wave
/// outside [`WAVES`] (the evidence would be stale).
pub fn bake(
    root: &Path,
    motions: &crate::fishing_motions::FishingMotions,
) -> Result<FishingSounds, String> {
    let mut played: Vec<u32> = motions
        .races
        .iter()
        .flat_map(|r| r.rods.iter())
        .flat_map(|r| r.waves())
        .collect();
    played.sort_unstable();
    played.dedup();
    if played != WAVES {
        return Err(format!(
            "Fishing rods play waves {played:?}, not {WAVES:?}."
        ));
    }
    let mut waves = Vec::new();
    for id in WAVES {
        let path = root.join(sewave::wave_path(id));
        let mut bytes = Vec::new();
        File::open(&path)
            .map_err(|e| format!("{}: {e}", path.display()))?
            .take(MAX_SOURCE as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        sewave::decode(&bytes).map_err(|e| format!("fishing sound {id}: {e}"))?;
        waves.push((id, bytes));
    }
    let s = FishingSounds { waves };
    s.validate()?;
    Ok(s)
}

pub fn read(path: &Path) -> Result<FishingSounds, String> {
    let mut b = Vec::new();
    File::open(path)
        .map_err(|e| format!("Open fishing sound cache: {e}"))?
        .take(MAX_BYTES as u64 + 1)
        .read_to_end(&mut b)
        .map_err(|e| e.to_string())?;
    FishingSounds::parse(&b)
}

pub fn write(path: &Path, sounds: &FishingSounds) -> Result<(), String> {
    crate::area::write_payload(path, &sounds.encode()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A minimal ADPCM `SeWave` of `blocks` silent blocks (as `ui_sounds`).
    fn wave(id: u32, blocks: u32) -> Vec<u8> {
        let data = vec![0x0C; 9 * blocks as usize];
        let mut b = vec![0u8; 0x30];
        b[..8].copy_from_slice(b"SeWave\0\0");
        for (at, v) in [
            (0x08, 0x30 + data.len() as u32),
            (0x10, id),
            (0x14, blocks),
            (0x18, u32::MAX),
            (0x1C, 48000),
            (0x24, 0x30),
        ] {
            b[at..at + 4].copy_from_slice(&v.to_le_bytes());
        }
        b[0x2A..0x2D].copy_from_slice(&[1, 16, 16]);
        b.extend(data);
        b
    }

    #[test]
    fn the_cache_round_trips_and_refuses_damage() {
        let s = FishingSounds {
            waves: WAVES
                .iter()
                .enumerate()
                .map(|(i, id)| (*id, wave(*id, i as u32 + 1)))
                .collect(),
        };
        let b = s.encode().unwrap();
        assert_eq!(FishingSounds::parse(&b).unwrap(), s);
        for w in WAVES {
            assert!(s.pcm(w).is_ok(), "{w}");
        }
        assert!(s.pcm(1).is_err());
        for i in 0..b.len() {
            let mut bad = b.clone();
            bad[i] ^= 1;
            assert!(FishingSounds::parse(&bad).is_err(), "byte {i}");
        }
        // A wave out of order or under another id is refused.
        let mut swapped = s.clone();
        swapped.waves.swap(0, 1);
        assert!(swapped.encode().is_err());
        let mut wrong = s.clone();
        wrong.waves[0].1 = wave(1, 1);
        assert!(wrong.encode().is_err());
    }
}
