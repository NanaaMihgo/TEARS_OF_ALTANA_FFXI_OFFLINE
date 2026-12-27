//! The sounds an area makes of its own: waterfalls, rivers, fires, bells,
//! birds and machines.
//!
//! Evidence (owned files; the client's behaviour checked against its code,
//! described here in the project's own words): an area file places them as
//! type-5 generators of create kind 0x3D in its `effe` and `mode` folders.
//! One whose flag word holds bit 12 starts with the area. Its own program
//! says how far it is heard, at which hours and how often, and may place it
//! on the point of a line (a river) nearest to the listener; those programs
//! are run by the shared generator code (`original_emote_particle`).
//!
//! Left out: the weather folders' sounds (`crate::weather`), doors and lifts
//! (they sound as they move), the folders of an event's own scenery (`ev..`)
//! and a sound another generator or a scheduler starts.
//!
//! One private file (`area.sounds`): the waves (the owned `.spw` bytes
//! unchanged) and per area its generators.
use crate::original_emote_particle::Particles;
use formats::{bgw::Music, sewave};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use world_core::area::fingerprint;

pub const FILE_NAME: &str = "area.sounds";
/// The cache stays below this.
pub const MAX_BYTES: usize = 256 * 1024 * 1024;
const MAX_WAVE: usize = 16 * 1024 * 1024;
const VERSION: u32 = 1;
const MAGIC: &[u8; 8] = b"TOASOUND";

/// An area's own sounds: the generators, and which of them start with it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Area {
    pub particles: Particles,
    pub direct: Vec<u16>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct AreaSounds {
    waves: BTreeMap<u32, Vec<u8>>,
    /// Per area its generators, packed ([`AreaSounds::area`]).
    areas: BTreeMap<u16, Vec<u8>>,
}

struct Reader<'a>(&'a [u8]);
impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        if n > self.0.len() {
            return Err("Area sound cache is truncated.".into());
        }
        let (a, b) = self.0.split_at(n);
        self.0 = b;
        Ok(a)
    }
    fn u16(&mut self) -> Result<u16, String> {
        Ok(u16::from_le_bytes(self.take(2)?.try_into().unwrap()))
    }
    fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
}

fn pack(area: &Area) -> Result<Vec<u8>, String> {
    let mut b = (area.direct.len() as u16).to_le_bytes().to_vec();
    for g in &area.direct {
        b.extend(g.to_le_bytes());
    }
    b.extend(crate::bundle::encode_weather_particles(
        &area.particles,
        &[],
    )?);
    Ok(b)
}

impl AreaSounds {
    /// (areas, waves).
    pub fn counts(&self) -> (usize, usize) {
        (self.areas.len(), self.waves.len())
    }
    pub fn area_ids(&self) -> impl Iterator<Item = u16> + '_ {
        self.areas.keys().copied()
    }
    /// An area's sounds, unpacked.
    pub fn area(&self, id: u16) -> Option<Result<Area, String>> {
        let read = |b: &[u8]| {
            let mut r = Reader(b);
            let direct = (0..r.u16()?).map(|_| r.u16()).collect::<Result<_, _>>()?;
            let (particles, schedules) = crate::bundle::decode_weather_particles(r.0)?;
            if !schedules.is_empty() {
                return Err("Area sounds hold schedules.".into());
            }
            Ok(Area { particles, direct })
        };
        self.areas.get(&id).map(|b| read(b))
    }
    pub fn pcm(&self, wave: u32) -> Option<Music> {
        sewave::decode(self.waves.get(&wave)?).ok()
    }
    pub fn encode(&self) -> Result<Vec<u8>, String> {
        let mut b = MAGIC.to_vec();
        b.extend(VERSION.to_le_bytes());
        b.extend((self.waves.len() as u32).to_le_bytes());
        for (id, bytes) in &self.waves {
            b.extend(id.to_le_bytes());
            b.extend((bytes.len() as u32).to_le_bytes());
            b.extend(bytes);
        }
        b.extend((self.areas.len() as u32).to_le_bytes());
        for (id, bytes) in &self.areas {
            b.extend(id.to_le_bytes());
            b.extend((bytes.len() as u32).to_le_bytes());
            b.extend(bytes);
        }
        let sum = fingerprint(&b);
        b.extend(sum.to_le_bytes());
        if b.len() > MAX_BYTES {
            return Err("Area sound cache exceeds its bound.".into());
        }
        Ok(b)
    }
    pub fn parse(b: &[u8]) -> Result<Self, String> {
        if b.len() > MAX_BYTES || b.len() < 28 {
            return Err("Invalid area sound cache size.".into());
        }
        let (body, sum) = b.split_at(b.len() - 8);
        if fingerprint(body).to_le_bytes() != sum {
            return Err("Invalid area sound cache checksum.".into());
        }
        let mut r = Reader(body);
        if r.take(8)? != MAGIC || r.u32()? != VERSION {
            return Err("Invalid area sound cache header.".into());
        }
        let mut out = Self::default();
        for _ in 0..r.u32()? {
            let id = r.u32()?;
            let n = r.u32()? as usize;
            if n > MAX_WAVE {
                return Err("Invalid area sound size.".into());
            }
            out.waves.insert(id, r.take(n)?.to_vec());
        }
        for _ in 0..r.u32()? {
            let id = r.u16()?;
            let n = r.u32()? as usize;
            out.areas.insert(id, r.take(n)?.to_vec());
        }
        if !r.0.is_empty() {
            return Err("Area sound cache has trailing bytes.".into());
        }
        Ok(out)
    }
}

pub fn read(path: &Path) -> Result<AreaSounds, String> {
    let b = std::fs::read(path).map_err(|e| format!("Open area sound cache: {e}"))?;
    AreaSounds::parse(&b)
}

pub fn write(path: &Path, sounds: &AreaSounds) -> Result<(), String> {
    crate::area::write_payload(path, &sounds.encode()?)
}

/// An owned wave the engine can decode, from whichever sound folder holds it.
fn wave(root: &Path, id: u32) -> Result<Vec<u8>, String> {
    let relative = sewave::wave_path(id);
    let path = (1..=9)
        .map(|n| match n {
            1 => root.join(&relative),
            n => root.join(relative.replacen("sound", &format!("sound{n}"), 1)),
        })
        .find(|p| p.is_file())
        .ok_or("the install has no such wave")?;
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    sewave::decode(&bytes).map_err(|e| e.to_string())?;
    Ok(bytes)
}

/// Bake the own sounds of every area in `areas`, and their waves.
pub fn bake(root: &Path, areas: std::ops::Range<u16>) -> Result<AreaSounds, String> {
    let tables = formats::ftable::FileTables::open(root).map_err(|e| e.to_string())?;
    let mut out = AreaSounds::default();
    let mut wanted = BTreeSet::new();
    for id in areas {
        let Some(bytes) = tables
            .resolve(formats::ftable::zone_slot(u32::from(id)))
            .and_then(|r| std::fs::read(formats::ftable::FileTables::path_for(root, &r)).ok())
        else {
            continue;
        };
        // An unused slot holds no area file.
        let (area, notes) = match crate::original_emote::weather::area_sounds(&bytes) {
            Ok(found) => found,
            Err(e) => {
                eprintln!("area {id}: no sounds: {e}");
                continue;
            }
        };
        for note in notes {
            eprintln!("area {id}: {note}");
        }
        if area.direct.is_empty() {
            continue;
        }
        wanted.extend(area.particles.generators().iter().filter_map(|g| g.wave()));
        out.areas.insert(id, pack(&area)?);
    }
    for id in wanted {
        match wave(root, id) {
            Ok(bytes) => {
                out.waves.insert(id, bytes);
            }
            // A name without its wave is silent, as in the client.
            Err(e) => eprintln!("area sound {id}: {e}"),
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cache_round_trips_and_refuses_damage() {
        let sounds = AreaSounds {
            waves: [(2024, vec![1, 2, 3])].into(),
            areas: [(103, pack(&Area::default()).unwrap())].into(),
        };
        let bytes = sounds.encode().unwrap();
        let back = AreaSounds::parse(&bytes).unwrap();
        assert_eq!(back, sounds);
        assert_eq!(back.area(103).unwrap().unwrap(), Area::default());
        assert!(back.area(104).is_none());
        for at in [0, 9, 20, bytes.len() - 9] {
            let mut bad = bytes.clone();
            bad[at] ^= 1;
            assert!(AreaSounds::parse(&bad).is_err(), "byte {at}");
        }
        assert!(AreaSounds::parse(&bytes[..bytes.len() - 1]).is_err());
    }

    /// Valkurm Dunes' waterfall, whose four sounds are heard at any hour.
    #[test]
    fn owned_waterfalls_sound_all_day() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let sounds = bake(Path::new(&root), 103..104).unwrap();
        let area = sounds.area(103).unwrap().unwrap();
        let falls: Vec<_> = area
            .direct
            .iter()
            .map(|g| &area.particles.generators()[usize::from(*g)])
            .filter(|g| g.name().starts_with(b"sef"))
            .collect();
        assert_eq!(falls.len(), 4);
        for g in falls {
            assert_eq!(g.wave(), Some(2024));
            assert!(g.keeps_one());
        }
        assert!(sounds.pcm(2024).is_some());
    }
}
