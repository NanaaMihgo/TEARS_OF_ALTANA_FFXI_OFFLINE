//! Zone weather state (re725): which weather each area shows now.
//!
//! **Engine-authored presentation policy.** The original client receives the
//! weather from the server; this offline engine has none, so it rolls its
//! own. Which weathers an area has is the set of weather folders its owned
//! zone file defines (`world_core`'s `content/weather/zone-weather.tsv`,
//! folder tags only; the schedule moved to `world_core::zone_weather` in
//! re764);
//! how often each comes up ([`BASE_WEIGHTS`]) and the slot length are
//! authored. Nothing here reaches a save or an event outcome: the weather
//! is a pure function of the area and the saved world clock, so Continue
//! shows the same weather without storing it (re764: the authority reads
//! the same function for weather-gated field monsters).
//!
//! [`Schedule::at`] gives the slot's weather and the blend from the previous
//! slot; [`look`] maps a weather to the Modern sky/weather intensities;
//! [`lightning`] schedules thunderstorm flashes. The Classic presenter
//! (`viewer::weather`) selects the same weather id from the owned cache.
use formats::weather::TAGS;
pub use world_core::zone_weather::{
    id_of, mix, name, parse, table, Table, BASE_WEIGHTS, BLEND_TICKS, SLOT_TICKS, TABLE,
};

/// Host ticks per real second.
const TICKS_PER_SECOND: f64 = 60.;

/// One area's weather now: `id` (TAGS index) and, during the first
/// [`BLEND_TICKS`] of a slot, the `previous` slot's weather with `blend`
/// rising 0 → 1 toward `id`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct State {
    pub id: u8,
    pub previous: u8,
    pub blend: f32,
    /// Ticks since the slot began.
    pub elapsed: u64,
}

/// The slot weather with its blend (the schedule is
/// `world_core::zone_weather`; the blend is presentation).
pub trait Schedule {
    /// The weather of `area` at host tick `tick` (the saved world clock).
    fn at(&self, area: u16, tick: u64) -> Option<State>;
}

impl Schedule for Table {
    fn at(&self, area: u16, tick: u64) -> Option<State> {
        let slot = tick / SLOT_TICKS;
        let id = self.pick(area, slot)?;
        let previous = if slot == 0 {
            id
        } else {
            self.pick(area, slot - 1)?
        };
        let elapsed = tick % SLOT_TICKS;
        let blend = if previous == id {
            1.
        } else {
            (elapsed as f32 / BLEND_TICKS as f32).min(1.)
        };
        Some(State {
            id,
            previous,
            blend,
            elapsed,
        })
    }
}

/// How one weather looks in the Modern sky and weather (engine-authored).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Look {
    /// Cloud cover 0..1 and storm darkness 0..1.
    pub coverage: f32,
    pub darkness: f32,
    pub overcast: f32,
    pub rain: f32,
    pub snow: f32,
    pub fog: f32,
    pub dust: f32,
    /// Thunderstorm lightning frequency 0..1.
    pub thunder: f32,
    /// Wind speed (world units per second).
    pub wind: f32,
}

/// The Modern look of a weather id.
pub fn look(id: u8) -> Look {
    let l = |coverage, darkness, overcast, rain, snow, fog, dust, thunder, wind| Look {
        coverage,
        darkness,
        overcast,
        rain,
        snow,
        fog,
        dust,
        thunder,
        wind,
    };
    match &TAGS.get(usize::from(id)).copied().unwrap_or(*b"suny") {
        b"fine" => l(0.32, 0., 0., 0., 0., 0., 0., 0., 2.),
        b"suny" => l(0.16, 0., 0., 0., 0., 0., 0., 0., 1.5),
        b"clod" => l(0.72, 0.15, 0.35, 0., 0., 0.05, 0., 0., 3.),
        b"mist" => l(0.55, 0.1, 0.5, 0., 0., 0.75, 0., 0., 1.),
        b"dryw" => l(0.1, 0., 0., 0., 0., 0.05, 0.12, 0., 2.),
        b"heat" => l(0.05, 0., 0., 0., 0., 0.1, 0.25, 0., 1.5),
        b"rain" => l(0.86, 0.45, 0.75, 0.6, 0., 0.2, 0., 0., 4.),
        b"squl" => l(0.95, 0.6, 0.85, 1., 0., 0.3, 0., 0., 9.),
        b"dust" => l(0.4, 0.1, 0.2, 0., 0., 0.2, 0.6, 0., 7.),
        b"sand" => l(0.5, 0.15, 0.3, 0., 0., 0.35, 1., 0., 11.),
        b"wind" => l(0.45, 0.05, 0.1, 0., 0., 0., 0.15, 0., 7.),
        b"stom" => l(0.7, 0.3, 0.5, 0., 0., 0.1, 0.3, 0., 13.),
        b"snow" => l(0.85, 0.25, 0.7, 0., 0.6, 0.25, 0., 0., 2.),
        b"bliz" => l(1., 0.4, 0.85, 0., 1., 0.5, 0., 0., 10.),
        b"thdr" => l(0.9, 0.65, 0.85, 0.5, 0., 0.2, 0., 0.5, 5.),
        b"bolt" => l(1., 0.8, 0.95, 0.9, 0., 0.3, 0., 1., 8.),
        b"aura" => l(0.2, 0., 0., 0., 0., 0., 0., 0., 1.),
        b"ligt" => l(0.1, 0., 0., 0., 0., 0., 0., 0., 1.),
        b"fogd" => l(0.8, 0.5, 0.8, 0., 0., 0.6, 0., 0., 1.),
        b"dark" => l(1., 0.9, 1., 0., 0., 0.25, 0., 0., 1.),
        _ => Look::default(),
    }
}

impl Look {
    pub fn lerp(self, to: Look, t: f32) -> Look {
        let t = t.clamp(0., 1.);
        let m = |a: f32, b: f32| a + (b - a) * t;
        Look {
            coverage: m(self.coverage, to.coverage),
            darkness: m(self.darkness, to.darkness),
            overcast: m(self.overcast, to.overcast),
            rain: m(self.rain, to.rain),
            snow: m(self.snow, to.snow),
            fog: m(self.fog, to.fog),
            dust: m(self.dust, to.dust),
            thunder: m(self.thunder, to.thunder),
            wind: m(self.wind, to.wind),
        }
    }
}

impl State {
    /// A fixed weather (forced by an event or a test override).
    pub fn fixed(id: u8) -> Self {
        Self {
            id,
            previous: id,
            blend: 1.,
            elapsed: SLOT_TICKS,
        }
    }
    /// The blended Modern look.
    pub fn look(&self) -> Look {
        look(self.previous).lerp(look(self.id), self.blend)
    }
    /// Ground wetness 0..1: rises while it rains and dries over half a slot
    /// after the rain stops.
    pub fn wetness(&self) -> f32 {
        let now = look(self.id).rain.max(look(self.id).snow * 0.4);
        let before = look(self.previous).rain.max(look(self.previous).snow * 0.4);
        let progress = self.elapsed as f32 / SLOT_TICKS as f32;
        let rising = if now > 0. {
            (progress * SLOT_TICKS as f32 / BLEND_TICKS as f32).min(1.)
        } else {
            0.
        };
        let drying = if before > 0. {
            (1. - progress * 2.).max(0.)
        } else {
            0.
        };
        rising.max(drying).clamp(0., 1.)
    }
}

/// The wind direction (unit x, z) for an area's slot.
pub fn wind_direction(area: u16, tick: u64) -> [f32; 2] {
    let h = mix(u64::from(area) ^ (tick / SLOT_TICKS) << 20 ^ 0x57494e44);
    let angle = (h % 3600) as f32 / 3600. * std::f32::consts::TAU;
    [angle.cos(), angle.sin()]
}

/// Lightning at host tick `tick` for a thunder frequency 0..1:
/// `(flash 0..1, bolt (seed, azimuth, strength))`. Deterministic: strikes
/// fall in 4-second windows chosen by a hash, each a double flicker.
pub fn lightning(area: u16, tick: u64, thunder: f32) -> (f32, Option<(f32, f32, f32)>) {
    if thunder <= 0. {
        return (0., None);
    }
    let seconds = tick as f64 / TICKS_PER_SECOND;
    let window = (seconds / 4.).floor() as u64;
    let h = mix(u64::from(area) << 40 ^ window ^ 0x4c49_4748);
    if (h % 1000) as f32 / 1000. > 0.3 * thunder {
        return (0., None);
    }
    let start = window as f64 * 4. + ((h >> 10) % 2500) as f64 / 1000.;
    let t = (seconds - start) as f32;
    if !(0. ..0.9).contains(&t) {
        return (0., None);
    }
    let pulse = |c: f32, w: f32| (-((t - c) / w).powi(2)).exp();
    let flash = (pulse(0.05, 0.05) + 0.7 * pulse(0.25, 0.07) + 0.4 * pulse(0.5, 0.1)).min(1.);
    let seed = ((h >> 24) % 997) as f32;
    let azimuth = ((h >> 34) % 6283) as f32 / 1000. - std::f32::consts::PI;
    let bolt = (t < 0.35).then_some((seed, azimuth, (1. - t / 0.35) * thunder.min(1.)));
    (flash * (0.5 + 0.5 * thunder), bolt)
}

/// `FFXI_WEATHER_FORCE=<tag>` (for testing and captures): every area shows
/// that weather. Unset by default; launchers never set it.
pub fn forced_from_environment() -> Option<u8> {
    let value = std::env::var("FFXI_WEATHER_FORCE").ok()?;
    let id = id_of(value.trim().to_ascii_lowercase().as_bytes());
    if id.is_none() {
        log::warn!("FFXI_WEATHER_FORCE={value:?} is not a weather tag; ignored");
    }
    id
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_built_in_table_lists_owned_weathers_per_area() {
        let t = table();
        assert!(t.len() > 250, "{}", t.len());
        // West Ronfaure and La Theine Plateau (owned folder sets).
        let names = |area| {
            t.weathers(area)
                .unwrap()
                .iter()
                .map(|(id, _)| name(*id))
                .collect::<Vec<_>>()
        };
        assert_eq!(names(100), ["clod", "fine", "mist", "suny"]);
        assert_eq!(names(102), ["clod", "fine", "mist", "rain", "suny", "wind"]);
        assert!(t.outdoor(100) && !t.outdoor(38));
        assert!(t.weathers(1000).is_none());
    }

    #[test]
    fn the_schedule_is_deterministic_and_reaches_every_listed_weather() {
        let t = table();
        let copy = parse(TABLE).unwrap();
        assert_eq!(&copy, t);
        assert_eq!(copy.digest(), t.digest());
        for area in [100, 102, 105, 123] {
            let listed: Vec<u8> = t
                .weathers(area)
                .unwrap()
                .iter()
                .map(|(id, _)| *id)
                .collect();
            let mut seen = std::collections::BTreeSet::new();
            for slot in 0..4000 {
                let id = t.pick(area, slot).unwrap();
                assert!(listed.contains(&id));
                assert_eq!(Some(id), copy.pick(area, slot), "same inputs, same weather");
                seen.insert(id);
            }
            assert_eq!(seen.len(), listed.len(), "area {area}: {seen:?}");
            // Within a slot the weather holds; the blend rises from the
            // previous slot's weather over the first 30 game minutes.
            let start = 77 * SLOT_TICKS;
            let a = t.at(area, start).unwrap();
            let b = t.at(area, start + SLOT_TICKS - 1).unwrap();
            assert_eq!(a.id, b.id);
            assert_eq!(b.blend, 1.);
            assert_eq!(a.previous, t.pick(area, 76).unwrap());
            if a.previous != a.id {
                assert_eq!(a.blend, 0.);
                assert!((t.at(area, start + BLEND_TICKS / 2).unwrap().blend - 0.5).abs() < 1e-6);
            }
        }
        // Different areas roll independently.
        let differ = (0..200)
            .filter(|s| t.pick(100, *s) != t.pick(101, *s))
            .count();
        assert!(differ > 50);
        // Weights: a zero weight removes a weather; overrides apply.
        let custom = parse("# FFXI_ZONE_WEATHER_V1\n7\tsuny:0 rain:5\n").unwrap();
        assert_eq!(custom.weathers(7), Some(&[(6u8, 5u16)][..]));
        assert!((0..50).all(|s| custom.pick(7, s) == Some(6)));
    }

    #[test]
    fn tables_refuse_bad_rows() {
        for bad in [
            "7\tsuny\n",
            "# FFXI_ZONE_WEATHER_V1\n7 suny\n",
            "# FFXI_ZONE_WEATHER_V1\n7\tsnowy\n",
            "# FFXI_ZONE_WEATHER_V1\n7\tsuny suny\n",
            "# FFXI_ZONE_WEATHER_V1\n7\tsuny\n7\train\n",
            "# FFXI_ZONE_WEATHER_V1\n7\tsuny:0\n",
            "# FFXI_ZONE_WEATHER_V1\nx\tsuny\n",
        ] {
            assert!(parse(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn looks_wetness_and_lightning_follow_the_weather() {
        let rain = id_of(b"rain").unwrap();
        let suny = id_of(b"suny").unwrap();
        let bolt = id_of(b"bolt").unwrap();
        assert!(look(rain).rain > 0. && look(rain).coverage > look(suny).coverage);
        assert_eq!(look(suny).rain, 0.);
        assert!(look(bolt).thunder > look(rain).thunder);
        // Wet while it rains, drying after.
        let raining = State {
            id: rain,
            previous: rain,
            blend: 1.,
            elapsed: SLOT_TICKS / 2,
        };
        assert_eq!(raining.wetness(), 1.);
        let after = |elapsed| State {
            id: suny,
            previous: rain,
            blend: 1.,
            elapsed,
        };
        assert!(after(0).wetness() > 0.99);
        assert!(after(SLOT_TICKS / 4).wetness() > 0.4);
        assert_eq!(after(SLOT_TICKS / 2).wetness(), 0.);
        // Blending looks.
        let half = State {
            id: rain,
            previous: suny,
            blend: 0.5,
            elapsed: BLEND_TICKS / 2,
        };
        assert!((half.look().rain - look(rain).rain * 0.5).abs() < 1e-6);
        // Lightning: none without thunder; deterministic; some strikes.
        assert_eq!(lightning(102, 12345, 0.), (0., None));
        let strikes = (0..60 * 600)
            .step_by(3)
            .filter(|t| lightning(122, *t, 1.).0 > 0.5)
            .count();
        assert!(strikes > 10, "{strikes}");
        for t in (0..6000).step_by(7) {
            assert_eq!(lightning(122, t, 1.), lightning(122, t, 1.));
        }
    }
}
