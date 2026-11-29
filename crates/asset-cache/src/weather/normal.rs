//! Deterministic ENGINE-AUTHORED presentation policy, not server probabilities.
use super::{checkpoint::resource_digest, runtime::Selection, Cache};
use crate::original_emote_particle::{weather::WeatherSimulation, Particles};
use std::sync::Arc;
pub const SLOT_TICKS: u64 = 30 * 144;
pub const TRANSITION_RAW: u64 = 3000;
pub const VERSION: u32 = 1;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stamp {
    pub area: u16,
    pub digest: u64,
    pub tick: u64,
}
#[derive(Clone, Debug)]
pub struct Profile {
    pub area: u16,
    pub baseline: u8,
    pub precipitation: Vec<u8>,
    pub digest: u64,
}
impl Profile {
    pub fn build(cache: &Cache, area: u16) -> Option<Self> {
        let records = &cache.areas.get(&area)?.folders;
        let effects = cache.effects.get(&area);
        let baseline = formats::weather::TAGS
            .iter()
            .enumerate()
            .find_map(|(id, tag)| {
                let records = records.get(tag)?;
                if records.is_empty() || records.iter().any(|r| r.sample().is_err()) {
                    return None;
                }
                let effect = effects.and_then(|e| e.get(tag));
                let set = Arc::new(effect.map_or_else(Particles::default, |e| e.particles.clone()));
                WeatherSimulation::new(set, effect.map_or(&[][..], |e| e.direct.as_slice()), 0)
                    .ok()?;
                Some(id as u8)
            })?;
        let precipitation = [6u8, 7, 12, 13]
            .into_iter()
            .filter(|id| *id != baseline)
            .filter(|id| {
                let tag = formats::weather::TAGS[usize::from(*id)];
                effects.and_then(|e| e.get(&tag)).is_some_and(|effect| {
                    effect.validate().is_ok()
                        && WeatherSimulation::normal_precipitation(
                            Arc::new(effect.particles.clone()),
                            &effect.direct,
                        )
                        .is_ok()
                })
            })
            .collect::<Vec<_>>();
        let mut profile = Self {
            area,
            baseline,
            precipitation,
            digest: 0,
        };
        let mut binding = Vec::from(b"engine-outdoor-normal-weather-v1".as_slice());
        binding.extend(VERSION.to_le_bytes());
        binding.extend(SLOT_TICKS.to_le_bytes());
        binding.extend(TRANSITION_RAW.to_le_bytes());
        for id in std::iter::once(baseline).chain(profile.precipitation.iter().copied()) {
            binding.push(id);
            binding.extend(
                resource_digest(cache, profile.selection(cache, id))
                    .ok()?
                    .to_le_bytes(),
            );
        }
        profile.digest = world_core::area::fingerprint(&binding);
        Some(profile)
    }
    pub fn target(&self, tick: u64) -> u8 {
        let slot = tick / SLOT_TICKS;
        if self.precipitation.is_empty() || slot & 1 == 0 {
            self.baseline
        } else {
            self.precipitation[((slot / 2) % self.precipitation.len() as u64) as usize]
        }
    }
    pub fn selection(&self, cache: &Cache, id: u8) -> Selection {
        let tag = formats::weather::TAGS[usize::from(id)];
        Selection {
            area: self.area,
            tag,
            source: cache
                .effects
                .get(&self.area)
                .and_then(|e| e.get(&tag))
                .map_or(0, |e| e.source),
        }
    }
    pub fn boundaries(&self, from: u64, to: u64) -> impl Iterator<Item = u64> {
        (from / SLOT_TICKS + 1..=to / SLOT_TICKS).map(|slot| slot * SLOT_TICKS)
    }
}
impl Stamp {
    pub fn validate(self, cache: &Cache, owners: &super::runtime::Owners) -> Result<(), String> {
        if owners.tick() != Some(self.tick)
            || Profile::build(cache, self.area).is_none_or(|p| {
                p.digest != self.digest
                    || owners.selected() != Some(p.selection(cache, p.target(self.tick)))
            })
        {
            return Err("normal weather policy/resources differ from checkpoint".into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        original_emote_particle::{
            weather::{tests::rain, Camera},
            Op,
        },
        weather::{checkpoint::Checkpoint, runtime::Owners, Effects},
    };
    use std::collections::BTreeMap;
    fn cache() -> Cache {
        let mut raw = [0; formats::weather::RECORD_BYTES];
        for at in [0x1c, 0x3c] {
            raw[at..at + 4].copy_from_slice(&100f32.to_le_bytes());
        }
        Cache {
            areas: BTreeMap::from([(
                203,
                formats::weather::Area {
                    folders: BTreeMap::from([(
                        *b"clod",
                        vec![formats::weather::Record { minute: 720, raw }],
                    )]),
                },
            )]),
            effects: BTreeMap::from([(
                203,
                [*b"rain", *b"squl", *b"snow", *b"bliz"]
                    .into_iter()
                    .enumerate()
                    .map(|(i, t)| {
                        (
                            t,
                            Effects {
                                source: i as u64 + 1,
                                particles: (*rain()).clone(),
                                direct: vec![0],
                                diagnostics: vec![
                                    "common type7/audio path remains unsupported".into()
                                ],
                            },
                        )
                    })
                    .collect(),
            )]),
            ..Default::default()
        }
    }
    #[test]
    fn weather_normal_general_capability_admission_and_host_slot_boundaries() {
        let mut cache = cache();
        let p = Profile::build(&cache, 203).unwrap();
        assert_eq!(
            (p.baseline, p.precipitation.clone()),
            (2, vec![6, 7, 12, 13])
        );
        let s = SLOT_TICKS;
        for (tick, expected) in [
            (0, 2),
            (s - 1, 2),
            (s, 6),
            (2 * s - 1, 6),
            (2 * s, 2),
            (3 * s, 7),
            (5 * s, 12),
            (7 * s, 13),
            (9 * s, 6),
            (69120, 2),
        ] {
            assert_eq!(p.target(tick), expected, "host tick {tick}");
        }
        assert_eq!(
            p.boundaries(s - 1, 3 * s + 5).collect::<Vec<_>>(),
            vec![s, 2 * s, 3 * s]
        );
        let effects = cache.effects.get_mut(&203).unwrap();
        effects.get_mut(b"rain").unwrap().direct.clear();
        effects.get_mut(b"squl").unwrap().particles.generators[0].ops[1].push(Op {
            code: 0xff,
            reg: 0,
            args: vec![],
        });
        effects.get_mut(b"snow").unwrap().particles.generators[0].anchor = 1;
        effects.get_mut(b"bliz").unwrap().particles.generators[0].ops[3].push(Op {
            code: 0x05,
            reg: 0,
            args: vec![],
        });
        let rejected = Profile::build(&cache, 203).unwrap();
        assert!(rejected.precipitation.is_empty());
        assert_ne!(rejected.digest, p.digest);
        assert_eq!(
            rejected.target(s),
            2,
            "unsupported resources retain ordinary lighting"
        );
        assert!(Profile::build(&cache, 204).is_none());
    }
    #[test]
    fn weather_normal_cpu_v2_binds_entire_policy_and_keeps_v1_exact() {
        let cache = cache();
        let profile = Profile::build(&cache, 203).unwrap();
        let mut owners = Owners::default();
        let tick = SLOT_TICKS;
        let selection = profile.selection(&cache, profile.target(tick));
        owners
            .select(
                selection,
                cache.effects.get(&203).and_then(|e| e.get(&selection.tag)),
                tick,
                0,
                Camera {
                    view: glam::Mat4::IDENTITY,
                    distance: 100.,
                },
                None,
            )
            .unwrap();
        let mut c = Checkpoint {
            owners,
            lighting: Some((203, *b"clod")),
            owner_lighting: vec![(selection, *b"clod")],
            normal: None,
        };
        let v1 = c.encode(&cache).unwrap();
        assert_eq!(&v1[8..12], &1u32.to_le_bytes());
        assert_eq!(
            Checkpoint::decode(&v1, &cache)
                .unwrap()
                .encode(&cache)
                .unwrap(),
            v1
        );
        c.normal = Some(Stamp {
            area: 203,
            digest: profile.digest,
            tick,
        });
        let v2 = c.encode(&cache).unwrap();
        assert_eq!(&v2[8..12], &2u32.to_le_bytes());
        assert_eq!(
            Checkpoint::decode(&v2, &cache)
                .unwrap()
                .encode(&cache)
                .unwrap(),
            v2
        );
        let mut different = cache.clone();
        // A future candidate changes, even though the active rain graph is unchanged.
        different
            .effects
            .get_mut(&203)
            .unwrap()
            .get_mut(b"snow")
            .unwrap()
            .source += 100;
        assert!(Checkpoint::decode(&v2, &different).is_err());
        assert!(Checkpoint::decode(&v1, &different).is_ok());
        c.normal.as_mut().unwrap().tick += 1;
        assert!(c.encode(&cache).is_err());
        c.normal.as_mut().unwrap().tick = 0;
        c.owners = Owners::default();
        c.owners
            .select(
                profile.selection(&cache, 6),
                cache.effects.get(&203).and_then(|e| e.get(b"rain")),
                0,
                0,
                Camera {
                    view: glam::Mat4::IDENTITY,
                    distance: 100.,
                },
                None,
            )
            .unwrap();
        assert!(
            c.encode(&cache).is_err(),
            "stamp cannot authenticate a wrong normal target"
        );
    }
    #[test]
    fn weather_normal_owned_capabilities_are_discovered_without_area_allowlist() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let cache = super::super::bake(std::path::Path::new(&root), &[109, 111]).unwrap();
        let rain = Profile::build(&cache, 109).unwrap();
        let snow = Profile::build(&cache, 111).unwrap();
        assert!(rain.precipitation.contains(&6));
        assert!(snow.precipitation.contains(&12));
        assert_eq!(snow.baseline, 2);
    }
}
