//! Stage G1: the owned interface sound effects (menu cursor, confirm,
//! cancel, error; target acquired and changed). Stage S3k adds the level-up
//! and level-down jingles: the owned `lvup` / `lvdw` routines play the
//! global type-0x3D sounds `0007` (wave 7, `se000007.spw`) and `0022`
//! (wave 22); the client itself plays nothing for message 9, so the engine
//! plays them on its own level change. These two chunks are read from the
//! event file `ROM/181/18.DAT` that holds both routines ([`LEVEL_BANK`]).
//! Stage S4g adds the main-menu open sound `0014` and the window-focus cycle
//! sound `0013` (HUD study §5, §6) from the same system bank as `0001`..`0004`.
//!
//! The client finds an interface sound by chunk name (`0001`..) through its
//! global type-0x3D lookup. Each chunk is a `SeSep` reference whose wave ID
//! names an owned `sound/win/se/se%03u/se%06u.spw` file
//! ([`formats::sewave`]); the rest of the `SeSep` payload is unused, exactly
//! as for the creation foley ([`crate::creation_sounds`]).
//!
//! The behaviour spec places these chunks in `ROM/67/123.DAT`, but that file
//! is the Galka creation sound bank (file ID 31743; its `0001` is a 5.8 s
//! Galka creation clip, wave 30001). Scanning every owned ROM DAT, the only
//! other file holding all of `0001`..`0004`, `0009`, `0010` is the resident
//! system file `ROM/0/0.DAT` (98 sound chunks), whose `00NN` chunks name
//! waves `NN` (`se000`, short interface cues, e.g. 0.61 s for `0001`). That
//! bank is used here.
//!
//! ## Cache
//! One private file (`ui.sfx`) holds, for each [`UiSound`], the owned
//! `.spw` bytes unchanged, each checked to decode at bake. Layout: magic,
//! version, rules fingerprint, entry count, then per entry `(name 4 ASCII
//! digits, wave id u32, length u32, bytes)`, then an FNV checksum of
//! everything before it. Decoding is canonical: every [`UiSound`] appears
//! exactly once in [`UiSound::ALL`] order, and each entry's header parses
//! with its wave ID.
use crate::creation_sounds::bank_waves;
use formats::{bgw::Music, sewave};
use std::{fs::File, io::Read, path::Path};
use world_core::area::fingerprint;

/// Cache file name.
pub const FILE_NAME: &str = "ui.sfx";
/// Install-relative bank of the interface sounds.
pub const BANK: &str = "ROM/0/0.DAT";
/// Install-relative bank of the level sounds: the event file whose `lvup`
/// and `lvdw` routines play its own `0007` and `0022` chunks.
pub const LEVEL_BANK: &str = "ROM/181/18.DAT";
/// The owned bank stays below this.
pub const MAX_BANK: usize = 16 * 1024 * 1024;
/// Every owned wave stays below this.
pub const MAX_SOURCE: usize = 2 * 1024 * 1024;
/// The cache stays below this.
pub const MAX_BYTES: usize = 16 * 1024 * 1024;
const VERSION: u32 = 3;
const MAGIC: &[u8; 8] = b"FFXIUISE";

fn rules() -> u64 {
    fingerprint(
        b"owned-ui-sounds-v3:rom-0-0:level-rom-181-18:type-3d-sesep-wave-id:sound-win-se-spw:raw-bytes:\
          decode-checked:cursor-confirm-cancel-error-target-acquired-changed:\
          level-up-0007-level-down-0022:menu-open-0014-focus-cycle-0013",
    )
}

/// One interface sound and the bank chunk that names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum UiSound {
    /// `0001`: menu cursor move.
    Cursor,
    /// `0002`: confirm / decide.
    Confirm,
    /// `0003`: cancel / close.
    Cancel,
    /// `0004`: error / not allowed.
    Error,
    /// `0009`: a target acquired from none.
    TargetAcquired,
    /// `0010`: switched to another target.
    TargetChanged,
    /// `0007`: level up (the `lvup` routine's sound, wave 7).
    LevelUp,
    /// `0022`: level down (the `lvdw` routine's sound, wave 22).
    LevelDown,
    /// `0014`: the main menu opens.
    MenuOpen,
    /// `0013`: the window-focus cycle.
    FocusCycle,
}

impl UiSound {
    pub const ALL: [Self; 10] = [
        Self::Cursor,
        Self::Confirm,
        Self::Cancel,
        Self::Error,
        Self::TargetAcquired,
        Self::TargetChanged,
        Self::LevelUp,
        Self::LevelDown,
        Self::MenuOpen,
        Self::FocusCycle,
    ];
    /// The install-relative bank holding the chunk.
    pub fn bank(self) -> &'static str {
        match self {
            Self::LevelUp | Self::LevelDown => LEVEL_BANK,
            _ => BANK,
        }
    }
    /// The bank chunk name.
    pub fn name(self) -> &'static str {
        match self {
            Self::Cursor => "0001",
            Self::Confirm => "0002",
            Self::Cancel => "0003",
            Self::Error => "0004",
            Self::TargetAcquired => "0009",
            Self::TargetChanged => "0010",
            Self::LevelUp => "0007",
            Self::LevelDown => "0022",
            Self::MenuOpen => "0014",
            Self::FocusCycle => "0013",
        }
    }
}

/// One owned interface sound.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UiEntry {
    pub sound: UiSound,
    pub wave_id: u32,
    /// The owned `.spw` file, unchanged.
    pub bytes: Vec<u8>,
}

/// All interface sounds, in [`UiSound::ALL`] order.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct UiSounds {
    pub entries: Vec<UiEntry>,
}

impl UiSounds {
    pub fn validate(&self) -> Result<(), String> {
        if self.entries.len() != UiSound::ALL.len() {
            return Err("Invalid interface sound count.".into());
        }
        for (e, want) in self.entries.iter().zip(UiSound::ALL) {
            let bad = || format!("Invalid interface sound {}.", e.sound.name());
            // The chunk name and wave ID share their last three digits.
            if e.sound != want
                || e.bytes.len() > MAX_SOURCE
                || e.sound.name()[1..] != format!("{:03}", e.wave_id % 1000)
            {
                return Err(bad());
            }
            let h = sewave::parse_header(&e.bytes).map_err(|err| format!("{}: {err}", bad()))?;
            if h.wave_id != e.wave_id {
                return Err(bad());
            }
        }
        Ok(())
    }

    pub fn entry(&self, sound: UiSound) -> Option<&UiEntry> {
        self.entries.iter().find(|e| e.sound == sound)
    }

    /// Decode one sound to PCM16.
    pub fn pcm(&self, sound: UiSound) -> Result<Music, String> {
        let e = self
            .entry(sound)
            .ok_or_else(|| format!("No interface sound {}.", sound.name()))?;
        sewave::decode(&e.bytes).map_err(|err| format!("interface sound {}: {err}", sound.name()))
    }

    pub fn encode(&self) -> Result<Vec<u8>, String> {
        self.validate()?;
        let mut b = Vec::new();
        b.extend(MAGIC);
        b.extend(VERSION.to_le_bytes());
        b.extend(rules().to_le_bytes());
        b.extend((self.entries.len() as u32).to_le_bytes());
        for e in &self.entries {
            b.extend(e.sound.name().as_bytes());
            b.extend(e.wave_id.to_le_bytes());
            b.extend((e.bytes.len() as u32).to_le_bytes());
            b.extend(&e.bytes);
        }
        b.extend(fingerprint(&b).to_le_bytes());
        if b.len() > MAX_BYTES {
            return Err("Interface sound cache exceeds its size bound.".into());
        }
        Ok(b)
    }

    pub fn decode(b: &[u8]) -> Result<Self, String> {
        let bad = || "Invalid interface sound cache extent/header/rules/checksum.".to_string();
        if b.len() > MAX_BYTES || b.len() < 8 {
            return Err(bad());
        }
        let (body, sum) = b.split_at(b.len() - 8);
        if fingerprint(body).to_le_bytes() != sum {
            return Err(bad());
        }
        let mut at = 0usize;
        let mut take = |n: usize| -> Result<&[u8], String> {
            let end = usize::checked_add(at, n).ok_or_else(bad)?;
            let v = body.get(at..end).ok_or_else(bad)?;
            at = end;
            Ok(v)
        };
        let word = |s: &[u8]| u32::from_le_bytes(s.try_into().unwrap());
        if take(8)? != MAGIC
            || take(4)? != VERSION.to_le_bytes()
            || take(8)? != rules().to_le_bytes()
        {
            return Err(bad());
        }
        let n = word(take(4)?) as usize;
        if n != UiSound::ALL.len() {
            return Err(bad());
        }
        let mut entries = Vec::with_capacity(n);
        for _ in 0..n {
            let name = take(4)?;
            let sound = UiSound::ALL
                .into_iter()
                .find(|s| s.name().as_bytes() == name)
                .ok_or_else(bad)?;
            let wave_id = word(take(4)?);
            let len = word(take(4)?) as usize;
            if len > MAX_SOURCE {
                return Err(bad());
            }
            entries.push(UiEntry {
                sound,
                wave_id,
                bytes: take(len)?.to_vec(),
            });
        }
        if at != body.len() {
            return Err(bad());
        }
        let sounds = Self { entries };
        sounds.validate()?;
        Ok(sounds)
    }
}

fn read_bounded(path: &Path, max: usize) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    File::open(path)
        .map_err(|e| format!("{}: {e}", path.display()))?
        .take(max as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    if bytes.len() > max {
        return Err(format!("{} exceeds its size bound.", path.display()));
    }
    Ok(bytes)
}

/// Copy the interface waves from the owned root, each checked to decode.
pub fn bake(root: &Path) -> Result<UiSounds, String> {
    let mut banks = std::collections::BTreeMap::new();
    for bank in [BANK, LEVEL_BANK] {
        banks.insert(
            bank,
            bank_waves(&read_bounded(&root.join(bank), MAX_BANK)?)?,
        );
    }
    let mut entries = Vec::new();
    for sound in UiSound::ALL {
        let &(_, wave_id) = banks[sound.bank()]
            .iter()
            .find(|(n, _)| n == sound.name())
            .ok_or_else(|| {
                format!(
                    "Interface sound {} is not in {}.",
                    sound.name(),
                    sound.bank()
                )
            })?;
        let path = root.join(sewave::wave_path(wave_id));
        let bytes = read_bounded(&path, MAX_SOURCE)?;
        sewave::decode(&bytes).map_err(|e| format!("{}: {e}", path.display()))?;
        entries.push(UiEntry {
            sound,
            wave_id,
            bytes,
        });
    }
    let sounds = UiSounds { entries };
    sounds.validate()?;
    Ok(sounds)
}

pub fn read(path: &Path) -> Result<UiSounds, String> {
    UiSounds::decode(&read_bounded(path, MAX_BYTES)?)
}

pub fn write(path: &Path, sounds: &UiSounds) -> Result<(), String> {
    crate::area::write_payload(path, &sounds.encode()?)
}

#[cfg(test)]
mod tests {
    use super::*;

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

    fn fixture() -> UiSounds {
        UiSounds {
            entries: UiSound::ALL
                .into_iter()
                .enumerate()
                .map(|(i, sound)| {
                    let id = sound.name().parse::<u32>().unwrap();
                    UiEntry {
                        sound,
                        wave_id: id,
                        bytes: wave(id, i as u32 + 1),
                    }
                })
                .collect(),
        }
    }

    #[test]
    fn ui_sound_cache_round_trips_and_rejects_tampering() {
        let s = fixture();
        let bytes = s.encode().unwrap();
        assert_eq!(UiSounds::decode(&bytes).unwrap(), s);
        assert_eq!(s.pcm(UiSound::Cursor).unwrap().samples.len(), 16);
        assert_eq!(s.pcm(UiSound::TargetChanged).unwrap().samples.len(), 96);
        assert_eq!(s.pcm(UiSound::Confirm).unwrap().rate, 48000);
        assert_eq!(s.pcm(UiSound::LevelUp).unwrap().samples.len(), 112);
        assert_eq!(s.entry(UiSound::LevelDown).unwrap().wave_id, 22);
        assert_eq!(s.entry(UiSound::MenuOpen).unwrap().wave_id, 14);
        assert_eq!(s.entry(UiSound::FocusCycle).unwrap().wave_id, 13);
        for at in [0, 9, 14, 22, 26, 30, bytes.len() / 2, bytes.len() - 1] {
            let mut bad = bytes.clone();
            bad[at] ^= 1;
            assert!(UiSounds::decode(&bad).is_err(), "byte {at}");
        }
        assert!(UiSounds::decode(&bytes[..bytes.len() - 1]).is_err());
        assert!(UiSounds::decode(&[]).is_err());
        let mut order = s.clone();
        order.entries.swap(0, 1);
        assert!(order.encode().is_err());
        let mut missing = s.clone();
        missing.entries.pop();
        assert!(missing.encode().is_err());
        let mut mismatch = s.clone();
        mismatch.entries[0].wave_id = 2;
        assert!(mismatch.encode().is_err());
        let mut digits = s.clone();
        digits.entries[5].wave_id = 11;
        digits.entries[5].bytes = wave(11, 1);
        assert!(digits.encode().is_err());
        let mut corrupt = s;
        corrupt.entries[2].bytes.truncate(10);
        assert!(corrupt.encode().is_err());
        assert!(UiSounds::default().encode().is_err());
    }

    /// Owned-data proof; runs only with FFXI_DATA_DIR set. Contract: every
    /// cue bakes and decodes; reference: the wave ids and lengths.
    #[test]
    fn owned_ui_sounds_bake_and_decode() {
        let Some(root) = owned_tests::install() else {
            return;
        };
        let sounds = bake(Path::new(&root)).unwrap();
        let sounds = UiSounds::decode(&sounds.encode().unwrap()).unwrap();
        for sound in UiSound::ALL {
            let m = sounds.pcm(sound).unwrap();
            assert!(!m.samples.is_empty() && m.rate > 0, "{sound:?}");
        }
        // The exact waves are the reference install's.
        if !owned_tests::is_reference() {
            return;
        }
        // The menu-open and focus-cycle cues are system waves 14 and 13.
        assert_eq!(sounds.entry(UiSound::MenuOpen).unwrap().wave_id, 14);
        assert_eq!(sounds.entry(UiSound::FocusCycle).unwrap().wave_id, 13);
        // The level jingles are waves 7 (about 5.78 s) and 22 (about 5.05 s).
        for (sound, wave, seconds) in [(UiSound::LevelUp, 7, 5.78), (UiSound::LevelDown, 22, 5.05)]
        {
            assert_eq!(sounds.entry(sound).unwrap().wave_id, wave);
            let m = sounds.pcm(sound).unwrap();
            let s = m.samples.len() as f64 / f64::from(m.rate * u32::from(m.channels));
            assert!((s - seconds).abs() < 0.02, "{sound:?} {s}");
        }
    }
}
