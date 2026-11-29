//! Bounded CPU-only weather checkpoint. No host/disk integration is implied.
use super::{
    runtime::{Owners, Selection},
    Cache,
};
pub const MAX_BYTES: usize = 96 * 1024 * 1024;
const MAGIC: &[u8; 8] = b"WEATCPU1";
const ALGORITHM: u64 = 0x5745_4154_0000_0001;

#[derive(Clone, Debug)]
pub struct Checkpoint {
    pub owners: Owners,
    pub lighting: Option<(u16, [u8; 4])>,
    pub owner_lighting: Vec<(Selection, [u8; 4])>,
    pub normal: Option<super::normal::Stamp>,
}
impl Checkpoint {
    pub fn encode(&self, cache: &Cache) -> Result<Vec<u8>, String> {
        self.validate_lighting(cache)?;
        if let Some(stamp) = self.normal {
            stamp.validate(cache, &self.owners)?;
        }
        let mut w = Writer::default();
        w.raw(MAGIC);
        let version = if self.owners.extended_state() {
            3
        } else if self.normal.is_some() {
            2
        } else {
            1
        };
        w.u32(version);
        w.u64(ALGORITHM);
        self.owners.encode_state(&mut w, cache)?;
        w.bool(self.lighting.is_some());
        if let Some((area, tag)) = self.lighting {
            w.u16(area);
            w.raw(&tag);
        }
        w.u32(self.owner_lighting.len() as u32);
        for (selection, tag) in &self.owner_lighting {
            w.selection(*selection);
            w.raw(tag);
        }
        if version == 3 {
            w.bool(self.normal.is_some());
        }
        if let Some(stamp) = self.normal {
            w.u16(stamp.area);
            w.u64(stamp.digest);
            w.u64(stamp.tick);
        }
        if w.0.len() > MAX_BYTES - 8 {
            return Err("weather checkpoint exceeds capacity; no particles dropped".into());
        }
        let sum = world_core::area::fingerprint(&w.0);
        w.u64(sum);
        Ok(w.0)
    }
    pub fn decode(bytes: &[u8], cache: &Cache) -> Result<Self, String> {
        if bytes.len() < 38 || bytes.len() > MAX_BYTES {
            return Err("invalid weather checkpoint extent".into());
        }
        let body = bytes.len() - 8;
        if world_core::area::fingerprint(&bytes[..body])
            != u64::from_le_bytes(bytes[body..].try_into().unwrap())
        {
            return Err("weather checkpoint checksum mismatch".into());
        }
        let mut r = Reader::new(&bytes[..body]);
        if r.take(8)? != MAGIC {
            return Err("unsupported weather checkpoint magic".into());
        }
        let version = r.u32()?;
        if !matches!(version, 1..=3) || r.u64()? != ALGORITHM {
            return Err("unsupported weather checkpoint algorithm".into());
        }
        let owners = Owners::decode_state(&mut r, cache)?;
        let lighting = if r.bool()? {
            Some((r.u16()?, r.array()?))
        } else {
            None
        };
        let count = r.count(32)?;
        let mut owner_lighting = Vec::with_capacity(count);
        for _ in 0..count {
            owner_lighting.push((r.selection()?, r.array()?));
        }
        let normal = if version == 2 || version == 3 && r.bool()? {
            Some(super::normal::Stamp {
                area: r.u16()?,
                digest: r.u64()?,
                tick: r.u64()?,
            })
        } else {
            None
        };
        if !r.done() {
            return Err("weather checkpoint trailing bytes".into());
        }
        let checkpoint = Self {
            owners,
            lighting,
            owner_lighting,
            normal,
        };
        checkpoint.validate_lighting(cache)?;
        // A canonical round trip also exercises state validation before exposure.
        if checkpoint.encode(cache)? != bytes {
            return Err("noncanonical weather checkpoint".into());
        }
        Ok(checkpoint)
    }
    fn validate_lighting(&self, cache: &Cache) -> Result<(), String> {
        let exists = |area, tag: &[u8; 4]| {
            cache
                .areas
                .get(&area)
                .is_some_and(|a| a.folders.contains_key(tag))
        };
        let fallback_matches = match (
            self.owners.selected(),
            self.lighting,
            self.owner_lighting.last(),
        ) {
            (None, None, None) => true,
            (Some(selected), Some((area, tag)), Some((owner, lighting))) => {
                selected == *owner && selected.area == area && tag == *lighting
            }
            _ => false,
        };
        if !fallback_matches
            || self.lighting.is_some_and(|(a, t)| !exists(a, &t))
            || self.owner_lighting.len() != self.owners.owner_count()
            || self
                .owner_lighting
                .iter()
                .zip(self.owners.weights())
                .any(|((owner, tag), (expected, _))| *owner != expected || !exists(owner.area, tag))
        {
            return Err("weather checkpoint lighting/owner mismatch".into());
        }
        Ok(())
    }
}

pub(crate) fn resource_digest(cache: &Cache, selection: Selection) -> Result<u64, String> {
    let area = cache
        .areas
        .get(&selection.area)
        .ok_or("weather checkpoint area is absent")?;
    let effects = cache
        .effects
        .get(&selection.area)
        .and_then(|a| a.get(&selection.tag));
    if effects.map_or(0, |e| e.source) != selection.source
        || !area.folders.contains_key(&selection.tag) && effects.is_none()
    {
        return Err("weather checkpoint selected resource differs".into());
    }
    let mut w = Writer::default();
    w.selection(selection);
    // All lighting folders of this area can supply a retained fallback.
    w.u32(area.folders.len() as u32);
    for (tag, records) in &area.folders {
        w.raw(tag);
        w.u32(records.len() as u32);
        for record in records {
            record.sample()?;
            w.u16(record.minute);
            w.raw(&record.raw);
        }
    }
    if let Some(effects) = effects {
        effects.validate()?;
        let blob = crate::bundle::encode_weather_particles(&effects.particles, &[])?;
        w.u32(blob.len() as u32);
        w.raw(&blob);
        w.u32(effects.direct.len() as u32);
        for id in &effects.direct {
            w.u16(*id);
        }
    }
    Ok(world_core::area::fingerprint(&w.0))
}

#[derive(Default)]
pub(crate) struct Writer(pub Vec<u8>);
impl Writer {
    pub fn raw(&mut self, v: &[u8]) {
        self.0.extend(v);
    }
    pub fn u8(&mut self, v: u8) {
        self.0.push(v);
    }
    pub fn bool(&mut self, v: bool) {
        self.u8(u8::from(v));
    }
    pub fn u16(&mut self, v: u16) {
        self.raw(&v.to_le_bytes());
    }
    pub fn u32(&mut self, v: u32) {
        self.raw(&v.to_le_bytes());
    }
    pub fn u64(&mut self, v: u64) {
        self.raw(&v.to_le_bytes());
    }
    pub fn f32(&mut self, v: f32) {
        self.u32(v.to_bits());
    }
    pub fn floats(&mut self, v: &[f32]) {
        for x in v {
            self.f32(*x);
        }
    }
    pub fn selection(&mut self, s: Selection) {
        self.u16(s.area);
        self.raw(&s.tag);
        self.u64(s.source);
    }
}
pub(crate) struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}
impl<'a> Reader<'a> {
    pub fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, at: 0 }
    }
    pub fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        let end = self
            .at
            .checked_add(n)
            .ok_or("weather checkpoint length overflow")?;
        let out = self
            .bytes
            .get(self.at..end)
            .ok_or("truncated weather checkpoint")?;
        self.at = end;
        Ok(out)
    }
    pub fn array<const N: usize>(&mut self) -> Result<[u8; N], String> {
        Ok(self.take(N)?.try_into().unwrap())
    }
    pub fn u8(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }
    pub fn bool(&mut self) -> Result<bool, String> {
        match self.u8()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err("invalid weather option/bool".into()),
        }
    }
    pub fn u16(&mut self) -> Result<u16, String> {
        Ok(u16::from_le_bytes(self.array()?))
    }
    pub fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.array()?))
    }
    pub fn u64(&mut self) -> Result<u64, String> {
        Ok(u64::from_le_bytes(self.array()?))
    }
    pub fn f32(&mut self) -> Result<f32, String> {
        let x = f32::from_bits(self.u32()?);
        if x.is_finite() {
            Ok(x)
        } else {
            Err("nonfinite weather state".into())
        }
    }
    pub fn floats<const N: usize>(&mut self) -> Result<[f32; N], String> {
        let mut out = [0.; N];
        for x in &mut out {
            *x = self.f32()?;
        }
        Ok(out)
    }
    pub fn count(&mut self, max: usize) -> Result<usize, String> {
        let n = self.u32()? as usize;
        if n <= max {
            Ok(n)
        } else {
            Err("weather checkpoint count exceeds capacity".into())
        }
    }
    pub fn selection(&mut self) -> Result<Selection, String> {
        Ok(Selection {
            area: self.u16()?,
            tag: self.array()?,
            source: self.u64()?,
        })
    }
    pub fn done(&self) -> bool {
        self.at == self.bytes.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        original_emote_particle::weather::{tests::rain, Camera},
        weather::Effects,
    };
    use glam::{Mat4, Vec3};
    use std::collections::BTreeMap;
    fn camera(eye: Vec3) -> Camera {
        Camera {
            view: Mat4::look_at_rh(eye, Vec3::ZERO, Vec3::Y),
            distance: 100.,
        }
    }
    fn cache() -> Cache {
        let mut raw = [0; formats::weather::RECORD_BYTES];
        for at in [0x1c, 0x3c] {
            raw[at..at + 4].copy_from_slice(&100f32.to_le_bytes());
        }
        let record = formats::weather::Record { minute: 720, raw };
        let mut rain = (*rain()).clone();
        rain.generators[0].interval[1] = 5;
        rain.generators[0].create.life_random = 7;
        let mut snow = rain.clone();
        snow.generators[0].create.flags = (1 << 26) | 1;
        snow.generators[0].create.position = [0., 0., 10.];
        Cache {
            areas: BTreeMap::from([(
                109,
                formats::weather::Area {
                    folders: [*b"suny", *b"rain", *b"snow"]
                        .into_iter()
                        .map(|t| (t, vec![record.clone()]))
                        .collect(),
                },
            )]),
            effects: BTreeMap::from([(
                109,
                BTreeMap::from([
                    (
                        *b"rain",
                        Effects {
                            source: 1,
                            particles: rain,
                            direct: vec![0],
                            diagnostics: vec![],
                        },
                    ),
                    (
                        *b"snow",
                        Effects {
                            source: 2,
                            particles: snow,
                            direct: vec![0],
                            diagnostics: vec![],
                        },
                    ),
                ]),
            )]),
            ..Default::default()
        }
    }
    fn select(
        owners: &mut Owners,
        cache: &Cache,
        tag: [u8; 4],
        tick: u64,
        duration: u64,
        cam: Camera,
    ) {
        let effects = cache.effects.get(&109).and_then(|a| a.get(&tag));
        owners
            .select(
                Selection {
                    area: 109,
                    tag,
                    source: effects.map_or(0, |e| e.source),
                },
                effects,
                tick,
                duration,
                cam,
                Some([0.5; 3]),
            )
            .unwrap();
    }
    fn capsule(owners: Owners) -> Checkpoint {
        let owner_lighting = owners
            .weights()
            .into_iter()
            .map(|(s, _)| (s, *b"suny"))
            .collect();
        Checkpoint {
            owners,
            lighting: Some((109, *b"suny")),
            owner_lighting,
            normal: None,
        }
    }
    fn equal_draws(a: &Owners, b: &Owners, camera: Camera) {
        assert_eq!(a.weights(), b.weights());
        assert_eq!(a.retained_quads(), b.retained_quads());
        let a = a.frames(camera).unwrap();
        let b = b.frames(camera).unwrap();
        assert_eq!(a.len(), b.len());
        for (a, b) in a.iter().zip(&b) {
            assert_eq!(a.resource, b.resource);
            assert_eq!(a.draws, b.draws);
        }
    }
    #[test]
    fn weather_checkpoint_cpu_preserves_rng_birth_frames_and_transition_retirement() {
        let cache = cache();
        let a = camera(Vec3::new(3., 4., 10.));
        let b = camera(Vec3::new(-4., 2., 13.));
        let mut owners = Owners::default();
        select(&mut owners, &cache, *b"rain", 5, 0, a);
        // Unstarted direct emitters survive a checkpoint at their birth tick.
        let bytes = capsule(owners.clone()).encode(&cache).unwrap();
        let mut resumed = Checkpoint::decode(&bytes, &cache).unwrap().owners;
        owners.advance_to(66, a, Some([0.5; 3])).unwrap();
        resumed.advance_to(66, a, Some([0.5; 3])).unwrap();
        equal_draws(&owners, &resumed, a);
        select(&mut owners, &cache, *b"snow", 66, 50, b);
        owners.advance_to(67, b, None).unwrap();
        let bytes = capsule(owners.clone()).encode(&cache).unwrap();
        let restored = Checkpoint::decode(&bytes, &cache).unwrap();
        assert_eq!(restored.encode(&cache).unwrap(), bytes);
        resumed = restored.owners;
        equal_draws(&owners, &resumed, a);
        equal_draws(&owners, &resumed, b);
        owners.advance_to(67, a, None).unwrap();
        assert_eq!(
            capsule(owners.clone()).encode(&cache).unwrap(),
            bytes,
            "unchanged tick is a true pause"
        );
        for tick in 68..130 {
            owners.advance_to(tick, a, None).unwrap();
            resumed.advance_to(tick, a, None).unwrap();
            equal_draws(&owners, &resumed, b);
            if tick == 68 {
                assert_eq!(
                    owners.owner_count(),
                    2,
                    "zero coefficient is retained for one boundary"
                );
            }
            if tick == 69 {
                assert_eq!(owners.owner_count(), 1);
            }
            assert_eq!(
                capsule(owners.clone()).encode(&cache).unwrap(),
                capsule(resumed.clone()).encode(&cache).unwrap()
            );
        }
    }
    #[test]
    fn weather_timed_retirement_keeps_successor_generators_and_drops_only_predecessor() {
        // re663: hard retirement destroys the predecessor's owned particles,
        // never the successor's. A successor with its own direct generators
        // (owned Pashhow suny) keeps live particles after the predecessor
        // retires, identical to the same successor selected alone.
        let cache = cache();
        let cam = camera(Vec3::new(0., 2., 10.));
        let mut owners = Owners::default();
        select(&mut owners, &cache, *b"rain", 0, 0, cam);
        owners.advance_to(60, cam, Some([0.5; 3])).unwrap();
        select(&mut owners, &cache, *b"snow", 60, 150, cam);
        let mut alone = Owners::default();
        select(&mut alone, &cache, *b"snow", 60, 0, cam);
        owners.advance_to(66, cam, Some([0.5; 3])).unwrap();
        alone.advance_to(66, cam, Some([0.5; 3])).unwrap();
        assert_eq!(
            owners.owner_count(),
            2,
            "150 units reach zero after six updates and survive that boundary"
        );
        owners.advance_to(67, cam, Some([0.5; 3])).unwrap();
        alone.advance_to(67, cam, Some([0.5; 3])).unwrap();
        assert_eq!(owners.owner_count(), 1, "predecessor hard-retired");
        assert!(
            owners.live_particles() > 0,
            "the successor's own generators stay live after retirement"
        );
        assert_eq!(owners.live_particles(), alone.live_particles());
        equal_draws(&owners, &alone, cam);
    }
    fn resign(bytes: &mut [u8]) {
        let n = bytes.len() - 8;
        let sum = world_core::area::fingerprint(&bytes[..n]);
        bytes[n..].copy_from_slice(&sum.to_le_bytes());
    }
    #[test]
    fn weather_checkpoint_cpu_rejects_corruption_and_changed_lighting_without_publication() {
        let mut resources = cache();
        let mut owners = Owners::default();
        let cam = camera(Vec3::new(0., 2., 10.));
        select(&mut owners, &resources, *b"rain", 10, 0, cam);
        owners.advance_to(51, cam, None).unwrap();
        let checkpoint = capsule(owners);
        let bytes = checkpoint.encode(&resources).unwrap();
        for offset in (0..bytes.len()).step_by(73) {
            let mut bad = bytes.clone();
            bad[offset] ^= 128;
            assert!(Checkpoint::decode(&bad, &resources).is_err());
        }
        for len in [0, 1, 20, bytes.len() - 8, bytes.len() - 1] {
            assert!(Checkpoint::decode(&bytes[..len], &resources).is_err());
        }
        // Recomputed checksums exercise semantic validation, not just damage detection.
        for (offset, value) in [(12, 255u32), (29, 33), (104, 1025)] {
            let mut bad = bytes.clone();
            bad[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
            resign(&mut bad);
            assert!(
                Checkpoint::decode(&bad, &resources).is_err(),
                "semantic corruption at {offset}"
            );
        }
        resources
            .areas
            .get_mut(&109)
            .unwrap()
            .folders
            .get_mut(b"suny")
            .unwrap()[0]
            .raw[0x38] ^= 1;
        assert!(
            Checkpoint::decode(&bytes, &resources).is_err(),
            "HHMM change must invalidate even unchanged effect source"
        );
        // Decode is a pure candidate operation; the retained original remains identical.
        let original = cache();
        assert_eq!(checkpoint.encode(&original).unwrap(), bytes);
        let mut empty = Checkpoint {
            owners: Owners::default(),
            lighting: None,
            owner_lighting: vec![],
            normal: None,
        };
        let bytes = empty.encode(&original).unwrap();
        assert_eq!(
            Checkpoint::decode(&bytes, &original)
                .unwrap()
                .encode(&original)
                .unwrap(),
            bytes
        );
        empty.owner_lighting.push((
            Selection {
                area: 109,
                tag: *b"suny",
                source: 0,
            },
            *b"suny",
        ));
        assert!(empty.encode(&original).is_err());
    }
    #[test]
    fn owned_weather_checkpoint_cpu_retains_full_rain_and_snow_on_cold_decode() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let cache = crate::weather::bake(std::path::Path::new(&root), &[109, 111]).unwrap();
        for (area, tag, lighting) in [(109, *b"rain", *b"suny"), (111, *b"snow", *b"clod")] {
            let effects = &cache.effects[&area][&tag];
            let selection = Selection {
                area,
                tag,
                source: effects.source,
            };
            let cam = camera(Vec3::new(0., 2., 4.));
            let mut owners = Owners::default();
            owners
                .select(selection, Some(effects), 0, 0, cam, Some([0.5; 3]))
                .unwrap();
            owners.advance_to(121, cam, Some([0.5; 3])).unwrap();
            let checkpoint = Checkpoint {
                owners,
                lighting: Some((area, lighting)),
                owner_lighting: vec![(selection, lighting)],
                normal: None,
            };
            if area == 109 {
                assert_eq!(checkpoint.owners.retained_quads(), 962);
                assert_eq!(checkpoint.owners.frames(cam).unwrap()[0].draws.len(), 942);
                let mut next_tick = checkpoint.owners.clone();
                next_tick.advance_to(122, cam, Some([0.5; 3])).unwrap();
                assert_eq!(
                    next_tick.retained_quads(),
                    962,
                    "elapsed122 keeps the same complete population"
                );
                assert_eq!(next_tick.frames(cam).unwrap()[0].draws.len(), 962,
                    "rai2's newest cohort advances from normalized age1/60 alpha0 to age2/60 alpha1");
            } else {
                // Four ~1sn cohorts of 250 and (re731) three admitted sky
                // quads; (re738) one admitted kind-0x39 flare particle.
                // snw1-8 are world-placed patches
                // whose 0x0a far cull (30) suppresses emission at this camera.
                assert_eq!(
                    checkpoint.owners.retained_quads(),
                    1004,
                    "full snow population must be retained"
                );
            }
            let bytes = checkpoint.encode(&cache).unwrap();
            let mut continued = Checkpoint::decode(&bytes, &cache).unwrap();
            assert_eq!(continued.encode(&cache).unwrap(), bytes);
            equal_draws(&checkpoint.owners, &continued.owners, cam);
            let moved = camera(Vec3::new(5., 3., 12.));
            let mut original = checkpoint.owners;
            original.advance_to(142, moved, None).unwrap();
            continued.owners.advance_to(142, moved, None).unwrap();
            equal_draws(&original, &continued.owners, moved);
        }
    }
}
