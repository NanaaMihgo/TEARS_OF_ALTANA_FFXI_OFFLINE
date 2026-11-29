//! Front end S2n: the owned character-creation foley sounds.
//!
//! Each race's creation performance fires the play events of its sound
//! timeline's track 0 (see [`formats::oc`]). An event names a type-0x3D
//! chunk (`%04d`) of the race's sound bank; that chunk is a `SeSep`
//! reference whose wave ID names an owned `sound/win/se/se%03u/se%06u.spw`
//! file ([`formats::sewave`]).
//!
//! ## Cache
//! One private file (`creation.sounds`) holds, for every race and every
//! distinct sound its track 0 plays, the owned `.spw` bytes unchanged, each
//! checked to decode at bake. Layout: magic, version, rules fingerprint,
//! entry count, then per entry `(race u32, name 4 ASCII digits, wave id u32,
//! length u32, bytes)`, then an FNV checksum of everything before it.
//! Decoding is canonical: entries are sorted by (race, name) without
//! duplicates, names are four digits sharing their last three with the wave
//! ID, and each entry's header parses with that wave ID.
//!
//! ## Runtime
//! [`events_between`] gives the events due between two body frames,
//! honouring the loop rewind; [`CreationSounds::pcm`] decodes one sound on
//! demand; [`foley_gain`] is the original's positional attenuation.
//! Chunk [`NON_POSITIONAL`] (`4056`) plays at full volume, unpositioned.
//! Events play at volume 127 (full) and centre pan.
use crate::creation_preview::{RaceCache, Slot, RACES};
use formats::{bgw::Music, oc, sewave};
use std::{fs::File, io::Read, path::Path};
use world_core::area::fingerprint;

/// Cache file name.
pub const FILE_NAME: &str = "creation.sounds";
/// Every owned wave stays below this.
pub const MAX_SOURCE: usize = 4 * 1024 * 1024;
/// The cache stays below this.
pub const MAX_BYTES: usize = 64 * 1024 * 1024;
const MAX_ENTRIES: usize = 4096;
const VERSION: u32 = 1;
const MAGIC: &[u8; 8] = b"FFXICRSE";
/// The one creation sound played without position.
pub const NON_POSITIONAL: &str = "4056";
/// Full volume within this distance (engine units).
pub const FULL_RADIUS: f32 = 3.0;
/// Silent beyond this distance (engine units).
pub const SILENT_RADIUS: f32 = 20.0;
/// The vertical part of the source → listener vector counts this much.
pub const VERTICAL_WEIGHT: f32 = 3.0;
/// Gain when the source is behind the listener.
pub const BEHIND_GAIN: f32 = 0.65;

fn rules() -> u64 {
    fingerprint(
        b"owned-creation-sounds-v1:per-race:timeline-track0-play-events:bank-sesep-wave-id:\
          sound-win-se-spw:raw-bytes:decode-checked:sorted-race-name",
    )
}

/// One owned creation sound.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SoundEntry {
    pub race: usize,
    /// Bank chunk name, four digits.
    pub name: String,
    pub wave_id: u32,
    /// The owned `.spw` file, unchanged.
    pub bytes: Vec<u8>,
}

impl SoundEntry {
    fn validate(&self) -> Result<(), String> {
        let bad = || format!("Invalid creation sound {}/{}.", self.race, self.name);
        let digits = self.name.len() == 4 && self.name.bytes().all(|b| b.is_ascii_digit());
        if self.race >= RACES
            || !digits
            || self.name[1..] != format!("{:03}", self.wave_id % 1000)
            || self.bytes.len() > MAX_SOURCE
        {
            return Err(bad());
        }
        let h = sewave::parse_header(&self.bytes).map_err(|e| format!("{}: {e}", bad()))?;
        if h.wave_id != self.wave_id {
            return Err(bad());
        }
        Ok(())
    }
}

/// All creation sounds, sorted by (race, name).
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct CreationSounds {
    pub entries: Vec<SoundEntry>,
}

impl CreationSounds {
    pub fn validate(&self) -> Result<(), String> {
        if self.entries.is_empty() || self.entries.len() > MAX_ENTRIES {
            return Err("Invalid creation sound count.".into());
        }
        for e in &self.entries {
            e.validate()?;
        }
        if self
            .entries
            .windows(2)
            .any(|w| (w[0].race, &w[0].name) >= (w[1].race, &w[1].name))
        {
            return Err("Creation sounds are not sorted and unique.".into());
        }
        Ok(())
    }

    pub fn entry(&self, race: usize, name: &str) -> Option<&SoundEntry> {
        self.entries
            .binary_search_by(|e| (e.race, e.name.as_str()).cmp(&(race, name)))
            .ok()
            .map(|i| &self.entries[i])
    }

    /// The raw owned `.spw` bytes of one sound.
    pub fn wave(&self, race: usize, name: &str) -> Option<&[u8]> {
        self.entry(race, name).map(|e| e.bytes.as_slice())
    }

    /// Decode one sound to PCM16 (48 kHz mono for every creation sound).
    pub fn pcm(&self, race: usize, name: &str) -> Result<Music, String> {
        let e = self
            .entry(race, name)
            .ok_or_else(|| format!("No creation sound {race}/{name}."))?;
        sewave::decode(&e.bytes).map_err(|err| format!("creation sound {race}/{name}: {err}"))
    }

    pub fn encode(&self) -> Result<Vec<u8>, String> {
        self.validate()?;
        let mut b = Vec::new();
        b.extend(MAGIC);
        b.extend(VERSION.to_le_bytes());
        b.extend(rules().to_le_bytes());
        b.extend((self.entries.len() as u32).to_le_bytes());
        for e in &self.entries {
            b.extend((e.race as u32).to_le_bytes());
            b.extend(e.name.as_bytes());
            b.extend(e.wave_id.to_le_bytes());
            b.extend((e.bytes.len() as u32).to_le_bytes());
            b.extend(&e.bytes);
        }
        b.extend(fingerprint(&b).to_le_bytes());
        if b.len() > MAX_BYTES {
            return Err("Creation sound cache exceeds its size bound.".into());
        }
        Ok(b)
    }

    pub fn decode(b: &[u8]) -> Result<Self, String> {
        let bad = || "Invalid creation sound cache extent/header/rules/checksum.".to_string();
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
        if n > MAX_ENTRIES {
            return Err(bad());
        }
        let mut entries = Vec::with_capacity(n);
        for _ in 0..n {
            let race = word(take(4)?) as usize;
            let name = String::from_utf8(take(4)?.to_vec()).map_err(|_| bad())?;
            let wave_id = word(take(4)?);
            let len = word(take(4)?) as usize;
            if len > MAX_SOURCE {
                return Err(bad());
            }
            entries.push(SoundEntry {
                race,
                name,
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

/// `(chunk name, wave id)` of every `SeSep` chunk of a race sound bank.
pub fn bank_waves(bank: &[u8]) -> Result<Vec<(String, u32)>, String> {
    let chunks = formats::rom::walk_chunks(bank).map_err(|e| format!("sound bank: {e}"))?;
    let mut out = Vec::new();
    for c in chunks.iter().filter(|c| c.declared & 0x7f == 0x3d) {
        let payload = bank
            .get(c.payload_at()..c.offset + c.region())
            .ok_or("Sound bank chunk outside the bank.")?;
        let id = sewave::sesep_wave_id(payload)
            .map_err(|e| format!("sound bank chunk {}: {e}", c.tag_str()))?
            .ok_or_else(|| format!("Sound bank chunk {} is not a SeSep.", c.tag_str()))?;
        out.push((c.tag_str(), id));
    }
    Ok(out)
}

/// Distinct sound names played by track 0 of a race's timeline, sorted.
pub fn foley_names(timeline: &oc::Timeline) -> Vec<String> {
    let mut names: Vec<String> = timeline
        .tracks
        .first()
        .map(|t| t.events.iter().filter_map(oc::Event::sound_name).collect())
        .unwrap_or_default();
    names.sort();
    names.dedup();
    names
}

/// Copy every race's foley waves from the owned root, each checked to
/// decode. `caches` are the eight race preview caches (any order).
pub fn bake(root: &Path, caches: &[RaceCache]) -> Result<CreationSounds, String> {
    let mut entries = Vec::new();
    for race in 0..RACES {
        let cache = caches
            .iter()
            .find(|c| c.race == race)
            .ok_or_else(|| format!("Missing creation preview cache for race {race}."))?;
        let timeline = oc::parse(cache.file(Slot::SoundTimeline))
            .map_err(|e| format!("race {race} sound timeline: {e}"))?;
        let waves = bank_waves(cache.file(Slot::SoundBank))?;
        for name in foley_names(&timeline) {
            let &(_, wave_id) = waves
                .iter()
                .find(|(n, _)| *n == name)
                .ok_or_else(|| format!("race {race}: sound {name} is not in the bank."))?;
            let path = root.join(sewave::wave_path(wave_id));
            let mut bytes = Vec::new();
            File::open(&path)
                .map_err(|e| format!("{}: {e}", path.display()))?
                .take(MAX_SOURCE as u64 + 1)
                .read_to_end(&mut bytes)
                .map_err(|e| format!("{}: {e}", path.display()))?;
            if bytes.len() > MAX_SOURCE {
                return Err(format!("{} exceeds the source bound.", path.display()));
            }
            sewave::decode(&bytes).map_err(|e| format!("{}: {e}", path.display()))?;
            entries.push(SoundEntry {
                race,
                name,
                wave_id,
                bytes,
            });
        }
    }
    let sounds = CreationSounds { entries };
    sounds.validate()?;
    Ok(sounds)
}

pub fn read(path: &Path) -> Result<CreationSounds, String> {
    let mut b = Vec::new();
    File::open(path)
        .map_err(|e| format!("Open creation sound cache: {e}"))?
        .take(MAX_BYTES as u64 + 1)
        .read_to_end(&mut b)
        .map_err(|e| format!("Read bounded creation sound cache: {e}"))?;
    CreationSounds::decode(&b)
}

pub fn write(path: &Path, sounds: &CreationSounds) -> Result<(), String> {
    crate::area::write_payload(path, &sounds.encode()?)
}

/// One foley event to start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoundEvent {
    /// Bank chunk name (four digits), the key of [`CreationSounds::pcm`].
    pub name: String,
    /// False only for [`NON_POSITIONAL`]; positional sounds sit at the hips
    /// ([`crate::creation_preview::Preview::root`]) and use [`foley_gain`].
    pub positional: bool,
}

/// Track-0 play events due when the body frame moves from `prev_frame` to
/// `frame`: those with `prev_frame < e.frame ≤ frame`. With no previous
/// frame, or when the frame went backwards (a loop wrap), the player rewinds
/// and fires every event with `e.frame ≤ frame`, as the original does.
pub fn events_between(
    timeline: &oc::Timeline,
    prev_frame: Option<i32>,
    frame: i32,
) -> Vec<SoundEvent> {
    let Some(track) = timeline.tracks.first() else {
        return Vec::new();
    };
    let after = prev_frame.filter(|&p| p <= frame);
    track
        .events
        .iter()
        .filter(|e| e.frame <= frame && after.is_none_or(|p| e.frame > p))
        .filter_map(|e| e.sound_name())
        .map(|name| SoundEvent {
            positional: name != NON_POSITIONAL,
            name,
        })
        .collect()
}

/// The original's per-frame foley attenuation for a source at `source`
/// heard from a camera at `eye` looking along unit `forward` (engine units,
/// Y up): full within [`FULL_RADIUS`], linear to silent at
/// [`SILENT_RADIUS`] with the vertical offset counted ×[`VERTICAL_WEIGHT`],
/// and ×[`BEHIND_GAIN`] when the source is more than 0.1 behind the camera
/// plane. Returns a linear gain in `[0, 1]`; non-finite input gives 0.
pub fn foley_gain(eye: [f32; 3], forward: [f32; 3], source: [f32; 3]) -> f32 {
    let d = [
        eye[0] - source[0],
        VERTICAL_WEIGHT * (eye[1] - source[1]),
        eye[2] - source[2],
    ];
    let dist = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
    if !dist.is_finite() || forward.iter().any(|v| !v.is_finite()) {
        return 0.0;
    }
    let mut gain = if dist <= FULL_RADIUS {
        1.0
    } else if dist <= SILENT_RADIUS {
        1.0 - (dist - FULL_RADIUS) / (SILENT_RADIUS - FULL_RADIUS)
    } else {
        0.0
    };
    // Camera space looks along −z: depth z = −(source − eye)·forward.
    let ahead: f32 = (0..3).map(|k| (source[k] - eye[k]) * forward[k]).sum();
    if -ahead > 0.1 {
        gain *= BEHIND_GAIN;
    }
    gain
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

    fn fixture() -> CreationSounds {
        CreationSounds {
            entries: vec![
                SoundEntry {
                    race: 0,
                    name: "4001".into(),
                    wave_id: 24001,
                    bytes: wave(24001, 2),
                },
                SoundEntry {
                    race: 0,
                    name: "4056".into(),
                    wave_id: 24056,
                    bytes: wave(24056, 1),
                },
                SoundEntry {
                    race: 7,
                    name: "0001".into(),
                    wave_id: 30001,
                    bytes: wave(30001, 3),
                },
            ],
        }
    }

    #[test]
    fn creation_sound_cache_round_trips_and_rejects_tampering() {
        let s = fixture();
        let bytes = s.encode().unwrap();
        assert_eq!(CreationSounds::decode(&bytes).unwrap(), s);
        assert_eq!(s.pcm(7, "0001").unwrap().samples.len(), 48);
        assert_eq!(s.pcm(0, "4001").unwrap().rate, 48000);
        assert!(s.pcm(1, "4001").is_err());
        assert!(s.wave(0, "4056").is_some());
        for at in [0, 9, 14, 22, 26, 30, bytes.len() / 2, bytes.len() - 1] {
            let mut bad = bytes.clone();
            bad[at] ^= 1;
            assert!(CreationSounds::decode(&bad).is_err(), "byte {at}");
        }
        assert!(CreationSounds::decode(&bytes[..bytes.len() - 1]).is_err());
        let mut unsorted = s.clone();
        unsorted.entries.swap(0, 1);
        assert!(unsorted.encode().is_err());
        let mut dup = s.clone();
        dup.entries[1] = dup.entries[0].clone();
        assert!(dup.encode().is_err());
        let mut mismatch = s.clone();
        mismatch.entries[0].wave_id = 24002;
        assert!(mismatch.encode().is_err());
        let mut name = s.clone();
        name.entries[0].name = "40a1".into();
        assert!(name.encode().is_err());
        let mut race = s;
        race.entries[2].race = 8;
        assert!(race.encode().is_err());
        assert!(CreationSounds::default().encode().is_err());
    }

    fn timeline() -> oc::Timeline {
        let ev = |frame, argument| oc::Event {
            opcode: oc::Opcode::PlaySound,
            frame,
            argument,
        };
        oc::Timeline {
            unknown: [1, -1],
            track_count: 1,
            tracks: vec![oc::Track {
                cursor: -1,
                capacity: 4,
                events: vec![
                    ev(0, 4001),
                    ev(10, 4002),
                    ev(10, 4056),
                    oc::Event {
                        opcode: oc::Opcode::SetRegister1,
                        frame: 15,
                        argument: 3,
                    },
                    ev(20, 4003),
                ],
            }],
        }
    }

    #[test]
    fn events_follow_the_cursor_and_loop_rewind() {
        let t = timeline();
        let names = |p, f| -> Vec<String> {
            events_between(&t, p, f)
                .into_iter()
                .map(|e| e.name)
                .collect()
        };
        assert_eq!(names(None, 0), ["4001"]);
        assert_eq!(names(Some(0), 9), Vec::<String>::new());
        assert_eq!(names(Some(9), 12), ["4002", "4056"]);
        assert_eq!(names(Some(12), 12), Vec::<String>::new());
        assert_eq!(names(Some(12), 30), ["4003"]);
        assert_eq!(names(Some(30), 5), ["4001"]); // wrapped
        let e = events_between(&t, Some(9), 10);
        assert!(e[0].positional && !e[1].positional);
        // Same answers as the stateful cursor for a frame sequence.
        let mut c = oc::Cursor::new();
        let mut prev = None;
        for f in [0, 3, 10, 10, 18, 25, 2, 11, 40, 0] {
            let a: Vec<_> = c
                .advance(&t.tracks[0], f)
                .iter()
                .filter_map(|e| e.sound_name())
                .collect();
            assert_eq!(names(prev, f), a, "frame {f}");
            prev = Some(f);
        }
    }

    #[test]
    fn foley_gain_follows_the_original_falloff() {
        let fwd = [0.0, 0.0, -1.0];
        let at = |p: [f32; 3]| foley_gain([0.0; 3], fwd, p);
        assert_eq!(at([0.0, 0.0, -2.0]), 1.0);
        assert_eq!(at([0.0, 0.0, -3.0]), 1.0);
        assert!((at([0.0, 0.0, -11.5]) - 0.5).abs() < 1e-6);
        assert_eq!(at([0.0, 0.0, -20.0]), 0.0);
        assert_eq!(at([0.0, 0.0, -25.0]), 0.0);
        // Vertical offset counts three times: 1 up ≡ 3 away.
        assert_eq!(at([0.0, 1.0, 0.0]), 1.0);
        assert!((at([0.0, 2.0, 0.0]) - (1.0 - 3.0 / 17.0)).abs() < 1e-6);
        // Behind the camera.
        assert!((at([0.0, 0.0, 2.0]) - BEHIND_GAIN).abs() < 1e-6);
        assert_eq!(at([0.0, 0.0, 0.05]), 1.0);
        assert!((at([0.0, 0.0, 11.5]) - 0.5 * BEHIND_GAIN).abs() < 1e-6);
        assert_eq!(foley_gain([f32::NAN; 3], fwd, [0.0; 3]), 0.0);
        // A typical creation camera 6.25 units from the hips.
        assert!((at([0.0, 0.0, -6.25]) - 0.8088).abs() < 1e-3);
    }

    /// Owned-data proof; runs only with FFXI_DATA_DIR set.
    #[test]
    fn owned_hume_m_foley_bakes_and_decodes() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let root = Path::new(&root);
        let source = formats::dancer::Source::open(root).unwrap();
        let cache = crate::creation_preview::bake(&source, 0).unwrap();
        let timeline = oc::parse(cache.file(Slot::SoundTimeline)).unwrap();
        let names = foley_names(&timeline);
        assert_eq!(names.first().map(String::as_str), Some("4001"));
        let waves = bank_waves(cache.file(Slot::SoundBank)).unwrap();
        assert!(waves.iter().any(|(n, id)| n == "4001" && *id == 24001));
        // Bake only the Hume M part through the same path as `bake`.
        let entries = names
            .iter()
            .map(|n| {
                let id = waves.iter().find(|(w, _)| w == n).unwrap().1;
                SoundEntry {
                    race: 0,
                    name: n.clone(),
                    wave_id: id,
                    bytes: std::fs::read(root.join(sewave::wave_path(id))).unwrap(),
                }
            })
            .collect();
        let sounds = CreationSounds { entries };
        let sounds = CreationSounds::decode(&sounds.encode().unwrap()).unwrap();
        let m = sounds.pcm(0, "4001").unwrap();
        assert_eq!((m.rate, m.channels), (48000, 1));
        assert!((m.samples.len() as f32 / 48000.0 - 0.432).abs() < 1e-3);
        for e in &sounds.entries {
            sounds.pcm(0, &e.name).unwrap();
        }
    }
}
