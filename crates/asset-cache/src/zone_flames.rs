//! The visible flames of a zone's own lamps, candles, torches and fires, and
//! the other small images it places (sparkles, smoke, spray, glows).
//!
//! Evidence (owned files; the behaviour described in the project's own
//! words): a zone file places them as type-5 generators in its `effe`
//! folders, one per flame, each at its own position in the zone. One whose
//! flag word holds bit 12 starts with the area; its own program says how
//! near the camera it runs, how it grows and fades and at which hours. The
//! point light beside a lamp is another generator (`crate::zone_lights`).
//!
//! What is taken: auto-start generators whose image faces the camera.
//! ENGINE: a sprite set (create kind 0x0E, 0x21) is taken wherever it stands
//! and however it blends, a model (kind 0x0B) only when it is additive and
//! within [`NEAR_LIGHT`] of one of the zone's own lights, because the other
//! models are the water, beams and machines this module does not claim to
//! present. A magic circle drawn flat on the ground (a battlefield's Burning
//! Circle and the like) is taken whole, except its shimmer of the air and,
//! where they stand in a door's folder, the circles that a door switches.
//! Left out as for
//! `crate::area_sounds`: the weather, door and event folders.
//!
//! One private file (`zone.flames`), per zone a list of sets that
//! `original_emote_particle::weather::WeatherSimulation` runs.
use crate::original_emote_particle::Particles;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;
use world_core::area::fingerprint;

pub const FILE_NAME: &str = "zone.flames";
/// ENGINE: how near one of the zone's lights a model counts as its lamp's
/// (yalms).
pub const NEAR_LIGHT: f32 = 3.;
/// How far a flame runs whose program leaves the distance to the client
/// (its range op holds 0): the client's own default, in yalms.
pub const FAR: f32 = crate::original_emote_particle::ops_j::DEFAULT_FAR;
/// The cache stays below this.
pub const MAX_BYTES: usize = 512 * 1024 * 1024;
const MAX_SETS: usize = 64;
const VERSION: u32 = 1;
const MAGIC: &[u8; 8] = b"TOAFLAME";

/// Generators run together, and which of them start with the area.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Set {
    pub particles: Arc<Particles>,
    pub direct: Vec<u16>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ZoneFlames {
    /// Per zone its packed sets ([`ZoneFlames::zone`]).
    zones: BTreeMap<u16, Vec<u8>>,
}

struct Reader<'a>(&'a [u8]);
impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        if n > self.0.len() {
            return Err("Zone flame cache is truncated.".into());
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

fn pack(sets: &[Set]) -> Result<Vec<u8>, String> {
    if sets.len() > MAX_SETS {
        return Err("too many flame sets in a zone".into());
    }
    let mut b = (sets.len() as u16).to_le_bytes().to_vec();
    for set in sets {
        b.extend((set.direct.len() as u16).to_le_bytes());
        for g in &set.direct {
            b.extend(g.to_le_bytes());
        }
        let blob = crate::bundle::encode_weather_particles(&set.particles, &[])?;
        b.extend((blob.len() as u32).to_le_bytes());
        b.extend(blob);
    }
    Ok(b)
}

fn unpack(b: &[u8]) -> Result<Vec<Set>, String> {
    let mut r = Reader(b);
    let n = usize::from(r.u16()?);
    if n > MAX_SETS {
        return Err("Invalid zone flame set count.".into());
    }
    let mut sets = Vec::with_capacity(n);
    for _ in 0..n {
        let direct = (0..r.u16()?).map(|_| r.u16()).collect::<Result<_, _>>()?;
        let len = r.u32()? as usize;
        let (particles, schedules) = crate::bundle::decode_weather_particles(r.take(len)?)?;
        if !schedules.is_empty() {
            return Err("Zone flames hold schedules.".into());
        }
        sets.push(Set {
            particles: Arc::new(particles),
            direct,
        });
    }
    if !r.0.is_empty() {
        return Err("Zone flame sets have trailing bytes.".into());
    }
    Ok(sets)
}

impl ZoneFlames {
    pub fn zone_ids(&self) -> impl Iterator<Item = u16> + '_ {
        self.zones.keys().copied()
    }
    /// A zone's sets, unpacked.
    pub fn zone(&self, id: u16) -> Option<Result<Vec<Set>, String>> {
        self.zones.get(&id).map(|b| unpack(b))
    }
    pub fn encode(&self) -> Result<Vec<u8>, String> {
        let mut b = MAGIC.to_vec();
        b.extend(VERSION.to_le_bytes());
        b.extend((self.zones.len() as u32).to_le_bytes());
        for (id, bytes) in &self.zones {
            b.extend(id.to_le_bytes());
            b.extend((bytes.len() as u32).to_le_bytes());
            b.extend(bytes);
        }
        let sum = fingerprint(&b);
        b.extend(sum.to_le_bytes());
        if b.len() > MAX_BYTES {
            return Err("Zone flame cache exceeds its bound.".into());
        }
        Ok(b)
    }
    pub fn parse(b: &[u8]) -> Result<Self, String> {
        if b.len() > MAX_BYTES || b.len() < 24 {
            return Err("Invalid zone flame cache size.".into());
        }
        let (body, sum) = b.split_at(b.len() - 8);
        if fingerprint(body).to_le_bytes() != sum {
            return Err("Invalid zone flame cache checksum.".into());
        }
        let mut r = Reader(body);
        if r.take(8)? != MAGIC || r.u32()? != VERSION {
            return Err("Invalid zone flame cache header.".into());
        }
        let mut out = Self::default();
        for _ in 0..r.u32()? {
            let id = r.u16()?;
            let n = r.u32()? as usize;
            out.zones.insert(id, r.take(n)?.to_vec());
        }
        if !r.0.is_empty() {
            return Err("Zone flame cache has trailing bytes.".into());
        }
        Ok(out)
    }
}

pub fn read(path: &Path) -> Result<ZoneFlames, String> {
    let size = std::fs::metadata(path)
        .map_err(|e| format!("Open zone flame cache: {e}"))?
        .len();
    if size > MAX_BYTES as u64 {
        return Err("Zone flame cache is too large.".into());
    }
    let b = std::fs::read(path).map_err(|e| format!("Open zone flame cache: {e}"))?;
    ZoneFlames::parse(&b)
}

pub fn write(path: &Path, flames: &ZoneFlames) -> Result<(), String> {
    crate::area::write_payload(path, &flames.encode()?)
}

/// Bake the flames of every zone in `zones`.
pub fn bake(root: &Path, zones: std::ops::Range<u16>) -> Result<ZoneFlames, String> {
    use crate::original_emote_particle::weather::WeatherSimulation;
    let tables = formats::ftable::FileTables::open(root).map_err(|e| e.to_string())?;
    let file = |slot: usize| {
        tables
            .resolve(slot)
            .and_then(|r| std::fs::read(formats::ftable::FileTables::path_for(root, &r)).ok())
    };
    // The resident effect bank, for an image a zone names but does not hold.
    let system = file(0).map(std::rc::Rc::new);
    // The magic circles' models are encoded; without this pair they are left
    // out, and the viewer draws a stand-in.
    let decoder = crate::action_effects::owned_mmb_calibration(root).ok();
    let mut out = ZoneFlames::default();
    for id in zones {
        let Some(bytes) = file(formats::ftable::zone_slot(u32::from(id))) else {
            continue;
        };
        let (sets, notes) = match crate::original_emote::zone_flames::sets(
            id,
            &bytes,
            decoder.clone(),
            system.clone(),
        ) {
            Ok(found) => found,
            // An unused slot holds no zone file.
            Err(e) => {
                eprintln!("zone {id}: no flames: {e}");
                continue;
            }
        };
        for note in notes {
            eprintln!("zone {id}: {note}");
        }
        // A set the presenter would refuse is left out here, not at play.
        let sets: Vec<Set> = sets
            .into_iter()
            .filter(
                |s| match WeatherSimulation::new(s.particles.clone(), &s.direct, 1) {
                    Ok(_) => true,
                    Err(e) => {
                        eprintln!("zone {id}: a set of {} left out: {e}", s.direct.len());
                        false
                    }
                },
            )
            .collect();
        if !sets.is_empty() {
            out.zones.insert(id, pack(&sets)?);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cache_round_trips_and_refuses_damage() {
        let flames = ZoneFlames {
            zones: [(172, pack(&[Set::default(), Set::default()]).unwrap())].into(),
        };
        let bytes = flames.encode().unwrap();
        let back = ZoneFlames::parse(&bytes).unwrap();
        assert_eq!(back, flames);
        assert_eq!(back.zone(172).unwrap().unwrap().len(), 2);
        assert!(back.zone(173).is_none());
        for at in [0, 9, 20, bytes.len() - 9] {
            let mut bad = bytes.clone();
            bad[at] ^= 1;
            assert!(ZoneFlames::parse(&bad).is_err(), "byte {at}");
        }
        assert!(ZoneFlames::parse(&bytes[..bytes.len() - 1]).is_err());
    }

    /// Balga's Dais, Waughroon Shrine, Horlais Peak and Qu'Bia Arena each
    /// place four Burning Circles: at the way in and in the three arenas.
    #[test]
    fn owned_burning_circles_are_taken() {
        let Some(root) = owned_tests::install() else {
            return;
        };
        for zone in [139u16, 144, 146, 206] {
            let found = bake(Path::new(&root), zone..zone + 1).unwrap();
            let sets = found.zone(zone).unwrap().unwrap();
            let at: Vec<glam::Vec3> = sets
                .iter()
                .flat_map(|s| {
                    s.direct.iter().map(|g| {
                        let p = s.particles.generators()[usize::from(*g)]
                            .create()
                            .position();
                        glam::Vec3::new(p[0], -p[1], p[2])
                    })
                })
                .collect();
            for (_, id, _, place) in world_core::arenas::EXITS.iter().filter(|e| e.0 == zone) {
                let near = at
                    .iter()
                    .filter(|p| p.distance(glam::Vec3::from(*place)) < 1.)
                    .count();
                assert!(near >= 3, "{zone} {id:08x}: {near}");
            }
        }
    }

    /// Zeruhn Mines' lamps (folders `ramp` and `ram2`: a glow and a flame
    /// for each lamp), and Valkurm Dunes' fires, which are partly drawn by
    /// ordinary blending.
    #[test]
    fn owned_lamps_and_fires_are_taken() {
        use crate::original_emote_particle::Blend;
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let count = |zone: u16| {
            let found = bake(Path::new(&root), zone..zone + 1).unwrap();
            let sets = found.zone(zone).unwrap().unwrap();
            for s in &sets {
                assert!(s.particles.generators().len() <= 384);
                assert!(s.direct.windows(2).all(|p| p[0] < p[1]));
            }
            sets
        };
        let mines = count(172);
        assert!(mines.iter().map(|s| s.direct.len()).sum::<usize>() >= 150);
        let dunes = count(103);
        let letters: Vec<Blend> = dunes
            .iter()
            .flat_map(|s| {
                s.direct
                    .iter()
                    .map(|g| &s.particles.generators()[usize::from(*g)])
            })
            .flat_map(|g| g.ops(crate::original_emote_particle::Section::Init))
            .filter(|op| op.code() == 0x1e)
            .map(|op| Blend::of_letter(op.args()[0] as u8))
            .collect();
        assert!(letters.contains(&Blend::Alpha) && letters.contains(&Blend::Additive));
    }
}
