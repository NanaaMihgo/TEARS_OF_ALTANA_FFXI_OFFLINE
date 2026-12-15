//! re887: the viewer side of Settings > Graphics > Dynamic lighting (an
//! engine enhancement, off by default; see `renderer::lighting`).
//!
//! * Local lights: the zone's own point lights from the packaged owned
//!   light cache (`ui/zone.lights`, or `FFXI_ZONE_LIGHTS`; baked by
//!   `asset-cache`'s `bake_zone_lights`), switched by their own night
//!   curves, with an ENGINE flicker on fire-coloured lights. A package
//!   without the cache draws no zone lights (emitters still light).
//! * Sun and moon: [`celestial`] for the world clock, fed into the zone's
//!   own light rig by `weather::lighting_with` / `actor_lights_with`.
use asset_cache::zone_lights::{Cache, Zone};
use renderer::lighting::{flicker, flicker_seed, Celestial, DynamicLight, LightKind};
use std::path::PathBuf;

/// ENGINE: the owned range (the client's per-vertex reach) widened for
/// per-pixel shading, whose window fades a light out well before it.
pub const RANGE_SCALE: f32 = 1.5;

/// The packaged owned zone light cache.
pub struct ZoneLights {
    cache: Cache,
}

impl ZoneLights {
    /// `ui/zone.lights` beside the engine.
    pub fn packaged_path() -> Option<PathBuf> {
        let exe = std::env::current_exe().ok()?;
        Some(exe.parent()?.join("ui").join("zone.lights"))
    }

    /// `FFXI_ZONE_LIGHTS` when set, else [`Self::packaged_path`].
    pub fn load() -> Result<Self, String> {
        let path = std::env::var_os("FFXI_ZONE_LIGHTS")
            .map(PathBuf::from)
            .or_else(Self::packaged_path)
            .ok_or("no zone light cache path")?;
        asset_cache::zone_lights::read(&path)
            .map(Self::from_cache)
            .map_err(|e| format!("{}: {e}", path.display()))
    }

    pub fn from_cache(cache: Cache) -> Self {
        Self { cache }
    }

    pub fn zone(&self, zone: u16) -> Option<&Zone> {
        self.cache.zones.get(&zone)
    }

    /// The names of `zone`'s owned lights (the generators that place
    /// them), each once.
    pub fn names(&self, zone: u16) -> Vec<[u8; 4]> {
        let mut names: Vec<[u8; 4]> = self
            .zone(zone)
            .map_or_else(Vec::new, |z| z.lights.iter().map(|l| l.name).collect());
        names.sort_unstable();
        names.dedup();
        names
    }

    /// `zone`'s lights at day `phase`, flickering at `seconds`: each light
    /// at its owned strength times its night curve, those switched off
    /// dropped. With `engine` (re890, Dynamic lighting > Lamp lights), the
    /// cache's ENGINE lamp lights join the owned ones, after them.
    pub fn lights(&self, zone: u16, phase: f32, seconds: f32, engine: bool) -> Vec<DynamicLight> {
        let Some(zone) = self.zone(zone) else {
            return Vec::new();
        };
        let engine_lights = zone.engine.iter().map(|e| &e.light);
        zone.lights
            .iter()
            .chain(engine_lights.take(if engine { usize::MAX } else { 0 }))
            .filter_map(|light| {
                let level = zone.level(light, phase);
                if level <= 0.01 {
                    return None;
                }
                let color = light.color();
                let wobble = if is_fire(color) {
                    flicker(flicker_seed(light.position), seconds)
                } else {
                    1.
                };
                Some(DynamicLight {
                    position: light.position,
                    range: light.range * RANGE_SCALE,
                    color,
                    strength: light.strength * level * wobble,
                    kind: LightKind::Local,
                })
            })
            .collect()
    }
}

/// ENGINE: a fire-coloured light (warm: red over green over blue, clearly
/// red over blue) flickers; cool crystal and moonstone lights hold steady.
pub fn is_fire(rgb: [f32; 3]) -> bool {
    rgb[0] >= rgb[1] && rgb[1] >= rgb[2] && rgb[0] > 1.3 * rgb[2]
}

/// ENGINE: whether `at` is under a roof (a dungeon, a cave, a hall):
/// at least four of five rays straight up (one at `at`, four 6 units
/// around it) meet the area's collision within 80 units. A roofed spot
/// takes no sun, moon or sun shadows (a single arch or awning does not
/// count).
pub fn roofed(collision: &world_core::collision::CollisionWorld, at: glam::Vec3) -> bool {
    let up = glam::Vec3::Y * 80.;
    let start = at + glam::Vec3::Y * 1.5;
    [(0., 0.), (6., 0.), (-6., 0.), (0., 6.), (0., -6.)]
        .into_iter()
        .filter(|(x, z)| {
            let from = start + glam::Vec3::new(*x, 0., *z);
            collision.segment_hit(from, from + up).is_some()
        })
        .count()
        >= 4
}

/// ENGINE: how strongly the sun and moon shadows darken: fully by day,
/// by moonlight at half strength times the moon's light, and faintly
/// (a quarter) on a moonless night lit from opposite the sun.
pub fn shadow_strength(sky: &Celestial) -> f32 {
    let night = 0.25 + 0.25 * sky.moon_up * sky.moon_light;
    night + (1. - night) * sky.sun_up
}

/// The sun and moon for the world clock at day `phase` (the clock's own
/// phase, or an event's pinned hour), the moon by the calendar's phase.
pub fn celestial(clock: world_core::clock::WorldClock, phase: f32) -> Celestial {
    let sky = world_core::fishing::Sky::from_clock(clock);
    renderer::lighting::celestial(phase, sky.moon, sky.direction == 2)
}

#[cfg(test)]
mod tests {
    use super::*;
    use asset_cache::zone_lights::{Curve, Light};
    use std::collections::BTreeMap;

    fn cache() -> Cache {
        Cache {
            zones: BTreeMap::from([(
                230,
                Zone {
                    lights: vec![
                        Light {
                            name: *b"pl01",
                            position: [10., 2., -4.],
                            range: 6.,
                            strength: 8.,
                            rgb: [0xbc, 0x80, 0x1c],
                            curve: Some(0),
                        },
                        Light {
                            name: *b"pl02",
                            position: [0., 1., 0.],
                            range: 4.,
                            strength: 3.,
                            rgb: [0x60, 0x90, 0xc0],
                            curve: None,
                        },
                    ],
                    curves: vec![Curve {
                        name: *b"pttm",
                        keys: vec![
                            (0., 2.),
                            (0.25, 2.),
                            (0.3, 0.),
                            (0.8, 0.),
                            (0.85, 2.),
                            (1., 2.),
                        ],
                    }],
                    engine: Vec::new(),
                },
            )]),
        }
    }

    #[test]
    fn names_lists_each_owned_light_name_once() {
        let mut cache = cache();
        let zone = cache.zones.get_mut(&230).unwrap();
        let again = zone.lights[0];
        zone.lights.push(again);
        let lights = ZoneLights::from_cache(cache);
        assert_eq!(lights.names(230), [*b"pl01", *b"pl02"]);
        assert!(lights.names(1).is_empty());
    }

    #[test]
    fn engine_lamp_lights_join_only_with_their_part_on() {
        use asset_cache::zone_lights::{engine::ENGINE_NAME, EngineLight, EngineSource};
        let mut cache = cache();
        let zone = cache.zones.get_mut(&230).unwrap();
        let lamp = zone.lights[0];
        zone.engine.push(EngineLight {
            light: Light {
                name: ENGINE_NAME,
                position: [30., 2., -4.],
                ..lamp
            },
            model: *b"obj_light       ",
            source: EngineSource::SameModel,
        });
        let lights = ZoneLights::from_cache(cache);
        assert_eq!(lights.lights(230, 0., 0., false).len(), 2);
        let with = lights.lights(230, 0., 0., true);
        assert_eq!(with.len(), 3);
        assert_eq!(with[2].position, [30., 2., -4.]);
        assert_eq!(with[2].kind, LightKind::Local);
        // It keeps its owned twin's night curve: off at noon.
        assert_eq!(lights.lights(230, 0.5, 0., true).len(), 1);
    }

    #[test]
    fn zone_lights_follow_their_night_curve_and_fires_flicker() {
        let lights = ZoneLights::from_cache(cache());
        assert!(lights.lights(231, 0., 0., true).is_empty(), "no such zone");
        let night = lights.lights(230, 0.0, 0., true);
        assert_eq!(night.len(), 2);
        assert!(night.iter().all(|l| l.kind == LightKind::Local));
        // Noon: the street lamp is off, the cool light stays on, steady.
        let noon = lights.lights(230, 0.5, 0., true);
        assert_eq!(noon.len(), 1);
        assert_eq!(noon[0].strength, 3.);
        assert_eq!(lights.lights(230, 0.5, 7.3, true)[0].strength, 3.);
        // The warm lamp flickers around its owned strength.
        let samples: Vec<f32> = (0..120)
            .map(|i| lights.lights(230, 0.0, i as f32 / 30., true)[0].strength)
            .collect();
        assert!(samples.iter().all(|s| (6.5..=9.2).contains(s)));
        assert!(samples.iter().any(|s| (s - 8.).abs() > 0.2));
        assert!(is_fire([1.47, 1., 0.22]) && !is_fire([0.75, 1.13, 1.5]));
    }

    #[test]
    fn a_ceiling_over_the_spot_makes_it_roofed() {
        use world_core::collision::CollisionWorld;
        let floor = [[-50., 0., -50.], [50., 0., -50.], [0., 0., 50.]];
        let open = CollisionWorld::new([floor]);
        assert!(!roofed(&open, glam::Vec3::ZERO));
        let ceiling = |y: f32| [[-50., y, -50.], [0., y, 50.], [50., y, -50.]];
        let hall = CollisionWorld::new([floor, ceiling(12.)]);
        assert!(roofed(&hall, glam::Vec3::ZERO));
        // An arch overhead (one ray) is not a roof.
        let arch = [[-1., 10., -1.], [0., 10., 1.], [1., 10., -1.]];
        assert!(!roofed(
            &CollisionWorld::new([floor, arch]),
            glam::Vec3::ZERO
        ));
        // A ceiling far above (a sky dome) is not a roof either.
        assert!(!roofed(
            &CollisionWorld::new([floor, ceiling(200.)]),
            glam::Vec3::ZERO
        ));
    }

    #[test]
    fn moonlight_shadows_are_fainter_than_sunlight() {
        let day = renderer::lighting::celestial(0.5, 100, true);
        assert_eq!(shadow_strength(&day), 1.);
        let full = renderer::lighting::celestial(0., 100, true);
        assert!((shadow_strength(&full) - 0.5).abs() < 1e-5);
        let new = renderer::lighting::celestial(0., 0, true);
        assert!((shadow_strength(&new) - 0.25).abs() < 1e-5);
    }

    #[test]
    fn the_clock_moves_the_sun_and_moon() {
        let clock = world_core::clock::WorldClock::default();
        let noon = celestial(clock, 0.5);
        let midnight = celestial(clock, 0.);
        assert!(noon.sun[1] > 0.8 && midnight.sun[1] < -0.8);
        assert!((0.35..=1.).contains(&noon.moon_light));
    }
}
