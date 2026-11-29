//! re887: every zone's own point lights, baked from the owned zone files
//! into one private cache (`ui/zone.lights` in a package).
//!
//! A zone file keeps its placed light sources (street lamps, torches,
//! braziers, glowing crystals and fungus) as type-5 generator records of
//! create kind 0x47, the retained-light subtype the scene-effect cache also
//! reads (`event_effects`): the create op's position (zone frame, y down),
//! init op 0x58 (range, strength, then their multipliers minus one) and
//! init op 0x16 (packed colour, byte / 0x80, bytes R, G, B in memory order
//! as the client's particle and weather colours). A light may name a
//! keyframe record (type 0x19: day fraction, value pairs; Southern San
//! d'Oria's `pttm` is 2 from 20:20 to 05:48 and 0 from 07:24 to 18:55),
//! which switches street lamps on at night. The MZB's 76-byte light table
//! only names these lights per placement; it carries no light data.
//!
//! This module reads those records; how a light shades is the renderer's
//! (an engine enhancement, `renderer::lighting`). re890 adds ENGINE lights
//! for lamp props that keep no owned light ([`engine`]), kept apart from
//! the owned ones in [`Zone::engine`] and in their own cache row.
use std::{collections::BTreeMap, path::Path};

pub mod engine;
pub use engine::{EngineLight, EngineSource};

const MAGIC: &[u8; 8] = b"FFXILIT1";
/// The owned-only layout (re887); written while no zone has engine lights,
/// so an owned-only bake stays byte-identical to re887's.
const VERSION: u32 = 1;
/// re890: version 1 plus, per zone after its owned lights, a row of ENGINE
/// lights (each: the light, its lamp model id, its source byte).
const VERSION_ENGINE: u32 = 2;
const MAX_BYTES: usize = 64 * 1024 * 1024;
/// Lights one zone may keep (the owned census peaks near 230).
pub const MAX_LIGHTS: usize = 4096;
const MAX_KEYS: usize = 256;

/// One owned point light, in the engine frame (y up).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Light {
    /// The generator's four-character name (`pl01`, ...).
    pub name: [u8; 4],
    pub position: [f32; 3],
    /// Init 0x58 word 0 times (word 2 + 1).
    pub range: f32,
    /// Init 0x58 word 1 times (word 3 + 1).
    pub strength: f32,
    /// Init 0x16 bytes R, G, B (0x80 = 1).
    pub rgb: [u8; 3],
    /// The keyframe curve scaling it through the day, an index into the
    /// zone's [`Zone::curves`].
    pub curve: Option<u16>,
}

impl Light {
    /// The colour, 1 = the owned 0x80 unit.
    pub fn color(&self) -> [f32; 3] {
        self.rgb.map(|c| f32::from(c) / 128.)
    }
}

/// A day curve: (day fraction 0..1, value) keys in time order.
#[derive(Clone, Debug, PartialEq)]
pub struct Curve {
    pub name: [u8; 4],
    pub keys: Vec<(f32, f32)>,
}

impl Curve {
    /// The curve at day fraction `t`, linearly between keys (held at the
    /// ends).
    pub fn value(&self, t: f32) -> f32 {
        let t = if t.is_finite() { t.rem_euclid(1.) } else { 0. };
        let Some(first) = self.keys.first() else {
            return 1.;
        };
        if t <= first.0 {
            return first.1;
        }
        for pair in self.keys.windows(2) {
            let ((t0, v0), (t1, v1)) = (pair[0], pair[1]);
            if t <= t1 {
                let span = t1 - t0;
                return if span > 0. {
                    v0 + (v1 - v0) * (t - t0) / span
                } else {
                    v1
                };
            }
        }
        self.keys.last().map_or(1., |k| k.1)
    }

    /// The curve's largest value (its "fully on").
    pub fn peak(&self) -> f32 {
        self.keys.iter().map(|k| k.1).fold(0., f32::max)
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Zone {
    /// The zone file's own lights.
    pub lights: Vec<Light>,
    pub curves: Vec<Curve>,
    /// re890: ENGINE lights for lamp props without an owned light (never
    /// owned data; see [`engine`]).
    pub engine: Vec<EngineLight>,
}

impl Zone {
    /// How lit `light` is at day fraction `t`, 0..1: its curve over the
    /// curve's peak (ENGINE normalisation: the owned value scales the
    /// strength, and a curve's peak is taken as fully on), else 1.
    pub fn level(&self, light: &Light, t: f32) -> f32 {
        match light.curve.and_then(|i| self.curves.get(usize::from(i))) {
            Some(curve) => {
                let peak = curve.peak();
                if peak > 0. {
                    (curve.value(t) / peak).clamp(0., 1.)
                } else {
                    0.
                }
            }
            None => 1.,
        }
    }

    fn validate(&self) -> Result<(), String> {
        if self.lights.len() > MAX_LIGHTS
            || self.curves.len() > MAX_LIGHTS
            || self.engine.len() > MAX_LIGHTS
            || self
                .engine
                .iter()
                .any(|e| e.light.name != engine::ENGINE_NAME)
            || self
                .lights
                .iter()
                .chain(self.engine.iter().map(|e| &e.light))
                .any(|l| {
                    !l.position
                        .iter()
                        .chain([&l.range, &l.strength])
                        .all(|v| v.is_finite())
                        || l.range <= 0.
                        || l.strength < 0.
                        || l.curve.is_some_and(|c| usize::from(c) >= self.curves.len())
                })
            || self.curves.iter().any(|c| {
                c.keys.is_empty()
                    || c.keys.len() > MAX_KEYS
                    || c.keys
                        .iter()
                        .any(|(t, v)| !(0.0..=1.0).contains(t) || !v.is_finite())
                    || c.keys.windows(2).any(|w| w[0].0 > w[1].0)
            })
        {
            return Err("invalid zone light".into());
        }
        Ok(())
    }
}

/// Every baked zone's lights, keyed by zone id.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cache {
    pub zones: BTreeMap<u16, Zone>,
}

/// FNV-1a over the cache body (damage check, not a security hash).
fn checksum(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3)
    })
}

fn f32_at(data: &[u8], word: usize) -> Option<f32> {
    data.get(word * 4..word * 4 + 4)
        .map(|b| f32::from_le_bytes(b.try_into().unwrap()))
}

/// A keyframe record's (time, value) pairs, when it reads as one.
fn curve_keys(payload: &[u8]) -> Option<Vec<(f32, f32)>> {
    if payload.is_empty() || !payload.len().is_multiple_of(8) || payload.len() / 8 > MAX_KEYS {
        return None;
    }
    let keys: Vec<(f32, f32)> = payload
        .as_chunks::<8>()
        .0
        .iter()
        .map(|k| (f32_at(k, 0).unwrap(), f32_at(k, 1).unwrap()))
        .collect();
    let ordered = keys.windows(2).all(|w| w[0].0 <= w[1].0);
    let valid = keys
        .iter()
        .all(|(t, v)| (0.0..=1.0).contains(t) && v.is_finite());
    (ordered && valid).then_some(keys)
}

/// One zone file's own point lights.
pub fn zone_lights(bytes: &[u8]) -> Result<Zone, String> {
    let records = formats::rom::walk_chunks(bytes).map_err(|e| e.to_string())?;
    let payload = |r: &formats::rom::ChunkHead| {
        bytes
            .get(r.payload_at()..r.offset + r.region())
            .unwrap_or(&[])
    };
    // Keyframe records by (directory, name), and by name alone.
    let mut depth: Vec<[u8; 4]> = Vec::new();
    let mut keyed = BTreeMap::new();
    let mut named = BTreeMap::new();
    let mut lights = Vec::new();
    for r in &records {
        match r.declared & 0x7f {
            0 => {
                depth.pop();
            }
            1 => depth.push(r.tag),
            0x19 => {
                keyed.insert((depth.clone(), r.tag), r);
                named.entry(r.tag).or_insert(r);
            }
            5 => lights.push((depth.clone(), r)),
            _ => {}
        }
    }
    let mut zone = Zone::default();
    let mut curve_ids: BTreeMap<usize, u16> = BTreeMap::new();
    for (dir, r) in lights {
        let Ok(program) = formats::effect::parse_type5_program(payload(r)) else {
            continue;
        };
        let Some(first) = program.sections[1].commands.first() else {
            continue;
        };
        let Ok((create, _)) = crate::original_emote_particle::create(first.data) else {
            continue;
        };
        if create.kind() != 0x47 || create.life() != 0 || create.life_random() != 0 {
            continue;
        }
        let mut setter = None;
        let mut colour = None;
        let mut curve = None;
        for c in &program.sections[1].commands[1..] {
            match c.opcode() {
                0 => break,
                0x58 if c.data.len() == 16 => setter = Some(c.data),
                0x16 if c.data.len() == 4 => colour = Some([c.data[0], c.data[1], c.data[2]]),
                _ if c.data.len() == 12 && curve.is_none() => {
                    let name: [u8; 4] = c.data[4..8].try_into().unwrap();
                    curve = keyed
                        .get(&(dir.clone(), name))
                        .or_else(|| named.get(&name))
                        .copied();
                }
                _ => {}
            }
        }
        let (Some(setter), Some(rgb)) = (setter, colour) else {
            continue;
        };
        let word = |i| f32_at(setter, i).unwrap_or(0.);
        let range = word(0) * (word(2) + 1.);
        let strength = word(1) * (word(3) + 1.);
        let [x, y, z] = create.position();
        if !(range.is_finite() && range > 0. && strength.is_finite() && strength >= 0.) {
            continue;
        }
        let curve = curve
            .and_then(|c| Some((c.offset, c.tag, curve_keys(payload(c))?)))
            .map(|(offset, name, keys)| {
                *curve_ids.entry(offset).or_insert_with(|| {
                    zone.curves.push(Curve { name, keys });
                    (zone.curves.len() - 1) as u16
                })
            });
        zone.lights.push(Light {
            name: r.tag,
            position: [x, -y, z],
            range,
            strength,
            rgb,
            curve,
        });
        if zone.lights.len() > MAX_LIGHTS {
            return Err("too many zone lights".into());
        }
    }
    zone.validate()?;
    Ok(zone)
}

/// Bake every zone the install has (ids 0..=299, the original areas and
/// Seekers of Adoulin) that keeps at least one light, with re890's ENGINE
/// lamp lights when `engine` (else byte-identical to re887's owned bake).
pub fn bake(root: &Path, engine: bool) -> Result<Cache, String> {
    let tables = formats::ftable::FileTables::open(root).map_err(|e| e.to_string())?;
    let decoder = if engine {
        let literal = std::fs::read(root.join("ROM/0/75.DAT")).map_err(|e| e.to_string())?;
        let encoded = std::fs::read(root.join("ROM/0/126.DAT")).map_err(|e| e.to_string())?;
        Some(
            formats::mmb_encoded::Decoder::from_containers(&literal, &encoded)
                .map_err(|e| e.to_string())?,
        )
    } else {
        None
    };
    let mut cache = Cache::default();
    for zone in 0..=299u16 {
        let Some(file) = tables.resolve(formats::ftable::zone_slot(u32::from(zone))) else {
            continue;
        };
        let path = formats::ftable::FileTables::path_for(root, &file);
        let Ok(bytes) = std::fs::read(&path) else {
            continue;
        };
        let mut lights = match zone_lights(&bytes) {
            Ok(lights) => lights,
            Err(error) => {
                log::warn!("zone {zone} lights skipped: {error}");
                continue;
            }
        };
        if let Some(decoder) = &decoder {
            match engine::zone_props(&bytes, Some(decoder)) {
                Ok(props) => lights.engine = engine::engine_lights(&lights, &props),
                Err(error) => log::warn!("zone {zone} lamp props skipped: {error}"),
            }
        }
        if !lights.lights.is_empty() || !lights.engine.is_empty() {
            lights.validate()?;
            cache.zones.insert(zone, lights);
        }
    }
    Ok(cache)
}

impl Cache {
    /// Lights the cache keeps, owned and ENGINE.
    pub fn counts(&self) -> (usize, usize) {
        self.zones
            .values()
            .fold((0, 0), |(o, e), z| (o + z.lights.len(), e + z.engine.len()))
    }

    pub fn encode(&self) -> Result<Vec<u8>, String> {
        fn light(out: &mut Vec<u8>, l: &Light) {
            out.extend(l.name);
            for v in l.position.iter().chain([&l.range, &l.strength]) {
                out.extend(v.to_le_bytes());
            }
            out.extend(l.rgb);
            out.push(u8::from(l.curve.is_some()));
            out.extend(l.curve.unwrap_or(0).to_le_bytes());
        }
        let with_engine = self.zones.values().any(|z| !z.engine.is_empty());
        let mut out = MAGIC.to_vec();
        out.extend(if with_engine { VERSION_ENGINE } else { VERSION }.to_le_bytes());
        out.extend((self.zones.len() as u32).to_le_bytes());
        for (&id, zone) in &self.zones {
            zone.validate()?;
            out.extend(id.to_le_bytes());
            out.extend((zone.curves.len() as u32).to_le_bytes());
            for curve in &zone.curves {
                out.extend(curve.name);
                out.extend((curve.keys.len() as u32).to_le_bytes());
                for (t, v) in &curve.keys {
                    out.extend(t.to_le_bytes());
                    out.extend(v.to_le_bytes());
                }
            }
            out.extend((zone.lights.len() as u32).to_le_bytes());
            for l in &zone.lights {
                light(&mut out, l);
            }
            if with_engine {
                out.extend((zone.engine.len() as u32).to_le_bytes());
                for e in &zone.engine {
                    light(&mut out, &e.light);
                    out.extend(e.model);
                    out.push(e.source as u8);
                }
            }
        }
        let sum = checksum(&out);
        out.extend(sum.to_le_bytes());
        Ok(out)
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        let bad = || "invalid zone light cache".to_string();
        if bytes.len() < 24 || bytes.len() > MAX_BYTES || &bytes[..8] != MAGIC {
            return Err(bad());
        }
        let (body, tail) = bytes.split_at(bytes.len() - 8);
        if checksum(body).to_le_bytes() != tail {
            return Err(bad());
        }
        let mut at = 8;
        let mut take = |n: usize| -> Result<&[u8], String> {
            let slice = body.get(at..at + n).ok_or_else(bad)?;
            at += n;
            Ok(slice)
        };
        let u32_of = |b: &[u8]| u32::from_le_bytes(b.try_into().unwrap());
        let f32_of = |b: &[u8]| f32::from_le_bytes(b.try_into().unwrap());
        let with_engine = match u32_of(take(4)?) {
            VERSION => false,
            VERSION_ENGINE => true,
            _ => return Err("unsupported zone light cache version".into()),
        };
        let zones = u32_of(take(4)?) as usize;
        if zones > 1000 {
            return Err(bad());
        }
        let mut cache = Cache::default();
        for _ in 0..zones {
            let id = u16::from_le_bytes(take(2)?.try_into().unwrap());
            let curves = u32_of(take(4)?) as usize;
            if curves > MAX_LIGHTS {
                return Err(bad());
            }
            let mut zone = Zone::default();
            for _ in 0..curves {
                let name: [u8; 4] = take(4)?.try_into().unwrap();
                let count = u32_of(take(4)?) as usize;
                if count > MAX_KEYS {
                    return Err(bad());
                }
                let mut keys = Vec::with_capacity(count);
                for _ in 0..count {
                    keys.push((f32_of(take(4)?), f32_of(take(4)?)));
                }
                zone.curves.push(Curve { name, keys });
            }
            let lights = u32_of(take(4)?) as usize;
            if lights > MAX_LIGHTS {
                return Err(bad());
            }
            fn light<'b>(
                take: &mut impl FnMut(usize) -> Result<&'b [u8], String>,
            ) -> Result<Light, String> {
                let f32_of = |b: &[u8]| f32::from_le_bytes(b.try_into().unwrap());
                let name: [u8; 4] = take(4)?.try_into().unwrap();
                let v: Vec<f32> = (0..5)
                    .map(|_| take(4).map(f32_of))
                    .collect::<Result<_, _>>()?;
                let rgb: [u8; 3] = take(3)?.try_into().unwrap();
                let has = take(1)?[0];
                let curve = u16::from_le_bytes(take(2)?.try_into().unwrap());
                if has > 1 {
                    return Err("invalid zone light cache".into());
                }
                Ok(Light {
                    name,
                    position: [v[0], v[1], v[2]],
                    range: v[3],
                    strength: v[4],
                    rgb,
                    curve: (has == 1).then_some(curve),
                })
            }
            for _ in 0..lights {
                zone.lights.push(light(&mut take)?);
            }
            if with_engine {
                let count = u32_of(take(4)?) as usize;
                if count > MAX_LIGHTS {
                    return Err(bad());
                }
                for _ in 0..count {
                    let l = light(&mut take)?;
                    let model: [u8; 16] = take(16)?.try_into().unwrap();
                    let source = EngineSource::from_byte(take(1)?[0]).ok_or_else(bad)?;
                    zone.engine.push(EngineLight {
                        light: l,
                        model,
                        source,
                    });
                }
            }
            zone.validate()?;
            if cache.zones.insert(id, zone).is_some() {
                return Err(bad());
            }
        }
        if at != body.len() {
            return Err(bad());
        }
        Ok(cache)
    }
}

pub fn read(path: &Path) -> Result<Cache, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    Cache::decode(&bytes)
}

pub fn write(path: &Path, cache: &Cache) -> Result<(), String> {
    crate::area::write_payload(path, &cache.encode()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Cache {
        let curve = Curve {
            name: *b"pttm",
            keys: vec![
                (0., 2.),
                (0.2417, 2.),
                (0.3083, 0.),
                (0.7885, 0.),
                (0.8469, 2.),
                (1., 2.),
            ],
        };
        let lamp = Light {
            name: *b"pl39",
            position: [164.86534, 4.931401, 160.05528],
            range: 6.,
            strength: 8.,
            rgb: [0xbc, 0x80, 0x1c],
            curve: Some(0),
        };
        let brazier = Light {
            name: *b"pl01",
            position: [-3., 1., 2.],
            range: 12.,
            strength: 5.,
            rgb: [0x80, 0x41, 0x3d],
            curve: None,
        };
        Cache {
            zones: BTreeMap::from([
                (
                    230,
                    Zone {
                        lights: vec![lamp],
                        curves: vec![curve],
                        engine: vec![],
                    },
                ),
                (
                    193,
                    Zone {
                        lights: vec![brazier],
                        curves: vec![],
                        engine: vec![],
                    },
                ),
            ]),
        }
    }

    #[test]
    fn zone_light_cache_round_trips_and_rejects_damage() {
        let cache = sample();
        let bytes = cache.encode().unwrap();
        assert_eq!(Cache::decode(&bytes).unwrap(), cache);
        for at in [9, 20, bytes.len() / 2, bytes.len() - 9] {
            let mut bad = bytes.clone();
            bad[at] ^= 0x40;
            assert!(Cache::decode(&bad).is_err(), "byte {at}");
        }
        assert!(Cache::decode(&bytes[..bytes.len() - 1]).is_err());
        let mut broken = cache.clone();
        broken.zones.get_mut(&230).unwrap().lights[0].curve = Some(3);
        assert!(broken.encode().is_err());
        assert_eq!(
            Cache::decode(&Cache::default().encode().unwrap()).unwrap(),
            Cache::default()
        );
    }

    #[test]
    fn engine_lights_keep_their_own_row_and_owned_only_stays_version_one() {
        let owned_only = sample().encode().unwrap();
        assert_eq!(&owned_only[8..12], &VERSION.to_le_bytes());
        let mut cache = sample();
        let zone = cache.zones.get_mut(&230).unwrap();
        let mut model = [b' '; 16];
        model[..9].copy_from_slice(b"obj_light");
        zone.engine.push(EngineLight {
            light: Light {
                name: engine::ENGINE_NAME,
                position: [1., 2., 3.],
                ..zone.lights[0]
            },
            model,
            source: EngineSource::SameModel,
        });
        let bytes = cache.encode().unwrap();
        assert_eq!(&bytes[8..12], &VERSION_ENGINE.to_le_bytes());
        let back = Cache::decode(&bytes).unwrap();
        assert_eq!(back, cache);
        assert_eq!(back.counts(), (2, 1));
        assert_eq!(back.zones[&230].lights, sample().zones[&230].lights);
        // An engine light must carry the ENGINE name and a known source.
        let mut unnamed = cache.clone();
        unnamed.zones.get_mut(&230).unwrap().engine[0].light.name = *b"pl01";
        assert!(unnamed.encode().is_err());
        let mut bad = bytes.clone();
        let source_at = bytes.len() - 8 - 1;
        bad[source_at] = 9;
        let body = bad.len() - 8;
        let sum = checksum(&bad[..body]);
        bad[body..].copy_from_slice(&sum.to_le_bytes());
        assert!(Cache::decode(&bad).is_err());
    }

    #[test]
    fn night_curves_switch_lamps_on_and_off() {
        let cache = sample();
        let zone = &cache.zones[&230];
        let lamp = zone.lights[0];
        assert_eq!(lamp.color(), [0xbc as f32 / 128., 1., 0x1c as f32 / 128.]);
        let hour = |h: f32| zone.level(&lamp, h / 24.);
        assert_eq!(hour(0.), 1.);
        assert_eq!(hour(3.), 1.);
        assert_eq!(hour(12.), 0.);
        assert_eq!(hour(22.), 1.);
        // Dawn: off by 07:24, half way at about 06:36.
        assert!((hour(6.6) - 0.5).abs() < 0.05);
        assert_eq!(hour(7.5), 0.);
        // A light without a curve is always on.
        let caves = &cache.zones[&193];
        assert_eq!(caves.level(&caves.lights[0], 0.5), 1.);
    }

    /// A zone file with one light generator (create kind 0x47), its 0x58
    /// and 0x16 inits and a curve reference, and the keyframe record.
    fn zone_file() -> Vec<u8> {
        fn record(tag: &[u8; 4], kind: u32, payload: &[u8]) -> Vec<u8> {
            let region = (16 + payload.len()).next_multiple_of(16);
            let mut out = tag.to_vec();
            out.extend(((region as u32 / 16) << 7 | kind).to_le_bytes());
            out.extend([0; 8]);
            out.extend(payload);
            out.resize(region, 0);
            out
        }
        fn command(op: u8, data: &[u8]) -> Vec<u8> {
            let words = (4 + data.len()) / 4;
            let mut out = ((words as u32) << 8 | u32::from(op)).to_le_bytes().to_vec();
            out.extend(data);
            out
        }
        let mut create = vec![0u8; 44];
        for (i, v) in [164.86534f32, -4.931401, 160.05528].iter().enumerate() {
            create[16 + i * 4..20 + i * 4].copy_from_slice(&v.to_le_bytes());
        }
        create[0x1d] = 0x47;
        let mut setter = Vec::new();
        for v in [6f32, 8., 0., 0.] {
            setter.extend(v.to_le_bytes());
        }
        let mut reference = vec![0u8; 12];
        reference[4..8].copy_from_slice(b"pttm");
        let sections: [Vec<u8>; 4] = [
            command(0, &[]),
            [
                command(1, &create),
                command(0x16, &[0xbc, 0x80, 0x1c, 0x80]),
                command(0x58, &setter),
                command(0x6c, &reference),
                command(0, &[]),
            ]
            .concat(),
            command(0, &[]),
            command(0, &[]),
        ];
        let mut program = vec![0u8; 0x80];
        let mut at = 0x80;
        for (i, s) in sections.iter().enumerate() {
            program[0x70 + i * 4..0x74 + i * 4].copy_from_slice(&((at + 16) as u32).to_le_bytes());
            at += s.len();
        }
        program.extend(sections.concat());
        let mut keys = Vec::new();
        for (t, v) in [(0f32, 2f32), (0.3, 0.), (0.8, 0.), (1., 2.)] {
            keys.extend(t.to_le_bytes());
            keys.extend(v.to_le_bytes());
        }
        [
            vec![0u8; 0x20],
            record(b"pl  ", 1, &[]),
            record(b"pl39", 5, &program),
            record(b"pttm", 0x19, &keys),
            record(b"end\0", 0, &[]),
        ]
        .concat()
    }

    #[test]
    fn a_light_generator_reads_as_a_point_light() {
        let zone = zone_lights(&zone_file()).unwrap();
        assert_eq!(zone.lights.len(), 1, "{zone:?}");
        let light = zone.lights[0];
        assert_eq!(light.name, *b"pl39");
        assert_eq!(
            light.position,
            [164.86534, 4.931401, 160.05528],
            "y flipped up"
        );
        assert_eq!((light.range, light.strength), (6., 8.));
        assert_eq!(light.rgb, [0xbc, 0x80, 0x1c]);
        assert_eq!(zone.curves.len(), 1);
        assert_eq!(zone.curves[0].name, *b"pttm");
        assert_eq!(zone.level(&light, 0.5), 0.);
        assert_eq!(zone.level(&light, 0.), 1.);
    }

    #[test]
    fn owned_southern_san_doria_keeps_its_night_lamps() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let root = Path::new(&root);
        let tables = formats::ftable::FileTables::open(root).unwrap();
        let file = tables.resolve(formats::ftable::zone_slot(230)).unwrap();
        let bytes = std::fs::read(formats::ftable::FileTables::path_for(root, &file)).unwrap();
        let zone = zone_lights(&bytes).unwrap();
        assert_eq!(zone.lights.len(), 39);
        let lamp = zone.lights.iter().find(|l| l.name == *b"pl39").unwrap();
        assert_eq!(lamp.position, [164.86534, 4.931401, 160.05528]);
        assert_eq!((lamp.range, lamp.strength), (6., 8.));
        assert!(zone.lights.iter().all(|l| l.rgb == [0xbc, 0x80, 0x1c]));
        // The street lamps follow the zone's night curve; three (pl07-pl09,
        // indoors) have none and stay on.
        let curved = zone.lights.iter().filter(|l| l.curve == Some(0)).count();
        assert_eq!(curved, 36);
        let always: Vec<_> = zone
            .lights
            .iter()
            .filter(|l| l.curve.is_none())
            .map(|l| l.name)
            .collect();
        assert_eq!(always, [*b"pl09", *b"pl08", *b"pl07"], "file order");
        assert_eq!(zone.curves[0].name, *b"pttm");
        assert_eq!(zone.level(lamp, 0.), 1.);
        assert_eq!(zone.level(lamp, 0.5), 0.);
        let round = Cache {
            zones: BTreeMap::from([(230, zone)]),
        };
        assert_eq!(Cache::decode(&round.encode().unwrap()).unwrap(), round);
    }

    /// re890: Southern San d'Oria's dark sconces get ENGINE lights copied
    /// from their lit twins, none on top of an owned light.
    #[test]
    fn owned_southern_san_doria_dark_sconces_get_engine_lights() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let root = Path::new(&root);
        let tables = formats::ftable::FileTables::open(root).unwrap();
        let file = tables.resolve(formats::ftable::zone_slot(230)).unwrap();
        let bytes = std::fs::read(formats::ftable::FileTables::path_for(root, &file)).unwrap();
        let literal = std::fs::read(root.join("ROM/0/75.DAT")).unwrap();
        let encoded = std::fs::read(root.join("ROM/0/126.DAT")).unwrap();
        let decoder = formats::mmb_encoded::Decoder::from_containers(&literal, &encoded).unwrap();
        let zone = zone_lights(&bytes).unwrap();
        let props = engine::zone_props(&bytes, Some(&decoder)).unwrap();
        let sconces = props
            .iter()
            .filter(|p| p.object.id_str() == "obj_light")
            .count();
        assert_eq!(sconces, 183);
        let lights = engine::engine_lights(&zone, &props);
        assert_eq!(lights.len(), 120);
        for e in &lights {
            assert_eq!(e.source, EngineSource::SameModel);
            assert_eq!(&e.model[..9], b"obj_light");
            assert_eq!(e.light.name, engine::ENGINE_NAME);
            // Copied from an owned light of the same model.
            assert!(zone
                .lights
                .iter()
                .any(|l| (l.range, l.strength, l.rgb, l.curve)
                    == (e.light.range, e.light.strength, e.light.rgb, e.light.curve)));
            let at = glam::Vec3::from(e.light.position);
            assert!(zone
                .lights
                .iter()
                .all(|l| glam::Vec3::from(l.position).distance(at) >= engine::OWNED_CLEARANCE));
        }
    }

    /// re901: the reviewed table drops Outer Ra'Kaznar's wall panels
    /// (`light_kabe`, 321 lights under re890's word rule) and adds Ruhotz
    /// Silvermines' mine lamps (`ramp02`, which the word rule missed).
    #[test]
    fn owned_reviewed_lamp_table_drops_wall_panels_and_adds_mine_lamps() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let root = Path::new(&root);
        let tables = formats::ftable::FileTables::open(root).unwrap();
        let literal = std::fs::read(root.join("ROM/0/75.DAT")).unwrap();
        let encoded = std::fs::read(root.join("ROM/0/126.DAT")).unwrap();
        let decoder = formats::mmb_encoded::Decoder::from_containers(&literal, &encoded).unwrap();
        let engine_of = |id: u16| {
            let file = tables
                .resolve(formats::ftable::zone_slot(u32::from(id)))
                .unwrap();
            let bytes = std::fs::read(formats::ftable::FileTables::path_for(root, &file)).unwrap();
            let zone = zone_lights(&bytes).unwrap();
            let props = engine::zone_props(&bytes, Some(&decoder)).unwrap();
            let kabe = props
                .iter()
                .filter(|p| p.object.id_str() == "light_kabe")
                .count();
            (kabe, engine::engine_lights(&zone, &props))
        };
        let (kabe, rakaznar) = engine_of(274);
        assert_eq!(kabe, 321);
        assert!(rakaznar.is_empty(), "{}", rakaznar.len());
        let (_, ruhotz) = engine_of(93);
        let mine = ruhotz
            .iter()
            .filter(|e| e.model.starts_with(b"ramp02 "))
            .count();
        assert_eq!((ruhotz.len(), mine), (347, 329));
    }
}
