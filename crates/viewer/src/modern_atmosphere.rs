//! The Modern sky and weather for one frame (re725): the Settings choice,
//! the area and the world clock in; a `renderer::Atmosphere` and the scene
//! lighting adjustments out. Engine-authored presentation; nothing here
//! reaches the authority or a save.
//!
//! With weather Off (or Classic) and sky Classic this returns `None` and
//! leaves the lighting untouched, so the renderer draws exactly its
//! original frame.
use crate::settings::{AtmosphereSettings, SkyStyle, WeatherEffects};
use crate::zone_weather::{self, Schedule, State};
use renderer::atmosphere::{self, Atmosphere, ModernSky, ModernWeather};
use renderer::mesh::Lighting;

/// Host ticks per second.
const TICKS_PER_SECOND: f64 = 60.;
/// The cloud noise tiles every 5,200 world units (the shader's
/// `CLOUD_SCALE`), so the drift wraps seamlessly at that length.
const CLOUD_TILE: f64 = 5200.;
/// Cloud drift speed (world units per second).
const CLOUD_SPEED: f64 = 7.;

/// What one frame's atmosphere depends on.
#[derive(Clone, Copy, Debug)]
pub struct Inputs {
    pub settings: AtmosphereSettings,
    /// The area shown (`None`: no zone weather, e.g. a title shot without
    /// an area).
    pub area: Option<u16>,
    /// The world clock in host ticks (event time included).
    pub tick: u64,
    /// The day phase (0 midnight, 0.5 noon) the scene is lit for.
    pub phase: f32,
    /// An event's forced weather id (op 0x77), if any.
    pub forced: Option<u8>,
    /// The owned Classic weather lit this frame (its own fog and light).
    pub owned_lighting: bool,
}

/// `FFXI_WEATHER_FORCE`, read once.
pub fn forced_override() -> Option<u8> {
    static FORCED: std::sync::OnceLock<Option<u8>> = std::sync::OnceLock::new();
    *FORCED.get_or_init(zone_weather::forced_from_environment)
}

/// re731: `FFXI_WEATHER_HOUR=<hour 0-24, fractional>`, read once: a testing
/// override that holds the field's presented time of day (lighting, sky,
/// sun, moon, stars and weather sounds) outside events. Presentation only;
/// launchers never set it. Returns (day phase, daylight).
pub fn hour_override() -> Option<(f32, f32)> {
    static HOUR: std::sync::OnceLock<Option<(f32, f32)>> = std::sync::OnceLock::new();
    *HOUR.get_or_init(|| {
        let hour: f32 = std::env::var("FFXI_WEATHER_HOUR")
            .ok()?
            .trim()
            .parse()
            .ok()?;
        if !(0. ..24.).contains(&hour) {
            return None;
        }
        let phase = hour / 24.;
        // The world clock's own daylight curve at that phase.
        let sun = (std::f32::consts::TAU * (phase - 0.25)).sin();
        let t = ((sun + 0.15) / 1.15).clamp(0., 1.);
        log::info!("FFXI_WEATHER_HOUR holds the presented time at {hour:.2} h");
        Some((phase, t * t * (3. - 2. * t)))
    })
}

/// The weather an area shows at `tick`: an event's forced weather, else
/// the test override, else the zone schedule.
pub fn weather_state(area: u16, tick: u64, forced: Option<u8>) -> Option<State> {
    if let Some(id) = forced.or_else(forced_override) {
        return Some(State::fixed(id));
    }
    zone_weather::table().at(area, tick)
}

/// A per-area prevailing cloud drift direction.
fn prevailing(area: u16) -> [f32; 2] {
    let angle = (f32::from(area) * 2.399_963).rem_euclid(std::f32::consts::TAU);
    [angle.cos(), angle.sin()]
}

/// The Modern atmosphere for one frame, adjusting `lighting` for the
/// weather. `None` (and `lighting` untouched) unless a Modern choice
/// applies to this area.
pub fn frame(inputs: &Inputs, lighting: &mut Lighting) -> Option<Atmosphere> {
    let area = inputs.area?;
    let table = zone_weather::table();
    let modern_sky = inputs.settings.sky == SkyStyle::Modern && table.outdoor(area);
    let modern_weather = inputs.settings.weather == WeatherEffects::Modern && table.outdoor(area);
    if !modern_sky && !modern_weather {
        return None;
    }
    let state = weather_state(area, inputs.tick, inputs.forced);
    let look = state.map_or_else(|| zone_weather::look(1), |s| s.look());
    let sun = atmosphere::sun_direction(inputs.phase);
    let seconds = inputs.tick as f64 / TICKS_PER_SECOND;
    let time = (seconds % 3600.) as f32;
    let wind_dir = zone_weather::wind_direction(area, inputs.tick);
    let wind = [wind_dir[0] * look.wind, wind_dir[1] * look.wind];
    let drift = (seconds * CLOUD_SPEED % CLOUD_TILE) as f32;
    let dir = prevailing(area);
    let weather = state.filter(|_| modern_weather).map(|state| {
        let (flash, bolt) = zone_weather::lightning(area, inputs.tick, look.thunder);
        ModernWeather {
            rain: look.rain,
            snow: look.snow,
            wetness: state.wetness(),
            fog: look.fog,
            dust: look.dust,
            overcast: look.overcast,
            flash,
            bolt,
        }
    });
    let sky = modern_sky.then_some(ModernSky {
        quality: inputs.settings.clouds.adapter(),
        coverage: look.coverage,
        darkness: look.darkness,
    });
    if sky.is_none() && weather.is_none() {
        return None;
    }
    let mut fog_color = None;
    if !inputs.owned_lighting {
        if weather.is_some() {
            let dim = (1. - 0.45 * look.darkness - 0.15 * look.overcast).clamp(0.3, 1.);
            lighting.strength = (lighting.strength * dim).clamp(0., 1.);
            let thick = (look.fog + 0.5 * look.rain + 0.4 * look.snow + 0.6 * look.dust).min(1.);
            let near = lighting.fog[0] * (1. - 0.4 * thick);
            let far = (lighting.fog[1] * (1. - 0.4 * thick)).max(near + 1.);
            lighting.fog = [near, far];
        }
        if modern_sky {
            let horizon = atmosphere::horizon_color(sun, look.overcast, look.darkness);
            lighting.fog_color = Some(horizon);
        } else if weather.is_some() {
            let base = lighting.fog_color.unwrap_or(lighting.sky);
            let grey = base.iter().sum::<f32>() / 3.;
            let t = 0.6 * look.overcast;
            let greyed = base.map(|c| (c + (grey * 0.95 - c) * t).clamp(0., 1.));
            lighting.fog_color = Some(greyed);
            fog_color = Some(greyed);
        }
    } else if !modern_sky {
        fog_color = Some(lighting.fog_color.unwrap_or(lighting.sky));
    }
    Some(Atmosphere {
        sky,
        weather,
        time,
        sun,
        wind,
        cloud_offset: [dir[0] * drift, dir[1] * drift],
        fog_color,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::CloudQuality;

    fn inputs(weather: WeatherEffects, sky: SkyStyle, area: Option<u16>) -> Inputs {
        Inputs {
            settings: AtmosphereSettings {
                weather,
                sky,
                clouds: CloudQuality::Medium,
                baked_shading: true,
            },
            area,
            tick: 1_000_000,
            phase: 0.5,
            forced: None,
            owned_lighting: false,
        }
    }

    #[test]
    fn defaults_draw_nothing_and_leave_the_lighting_alone() {
        for weather in [WeatherEffects::Off, WeatherEffects::Classic] {
            let mut light = Lighting::day_night(0.5, 1.);
            let before = format!("{light:?}");
            assert!(frame(&inputs(weather, SkyStyle::Classic, Some(102)), &mut light).is_none());
            assert_eq!(format!("{light:?}"), before);
        }
        let mut light = Lighting::day_night(0.5, 1.);
        assert!(frame(
            &inputs(WeatherEffects::Modern, SkyStyle::Modern, None),
            &mut light
        )
        .is_none());
    }

    #[test]
    fn modern_choices_follow_the_zone_weather() {
        let rain = zone_weather::id_of(b"rain").unwrap();
        let suny = zone_weather::id_of(b"suny").unwrap();
        let mut wet = inputs(WeatherEffects::Modern, SkyStyle::Modern, Some(102));
        wet.forced = Some(rain);
        let mut light = Lighting::day_night(0.5, 1.);
        let a = frame(&wet, &mut light).unwrap();
        let w = a.weather.unwrap();
        assert!(w.rain > 0.5 && w.wetness == 1.);
        assert!(a.sky.unwrap().coverage > 0.8);
        assert!(light.fog[1] < 700. && light.strength < 1.);
        assert!(light.fog_color.is_some());
        let mut dry = wet;
        dry.forced = Some(suny);
        let mut light = Lighting::day_night(0.5, 1.);
        let b = frame(&dry, &mut light).unwrap();
        assert_eq!(b.weather.unwrap().rain, 0.);
        assert!(b.sky.unwrap().coverage < 0.3);
        // The same inputs give the same frame (deterministic schedule).
        let mut l1 = Lighting::day_night(0.3, 0.6);
        let mut l2 = Lighting::day_night(0.3, 0.6);
        let s = inputs(WeatherEffects::Modern, SkyStyle::Modern, Some(100));
        assert_eq!(frame(&s, &mut l1), frame(&s, &mut l2));
        // Sky only: no weather passes; an indoor area keeps the classic sky.
        let mut light = Lighting::day_night(0.5, 1.);
        let only = frame(
            &inputs(WeatherEffects::Off, SkyStyle::Modern, Some(100)),
            &mut light,
        )
        .unwrap();
        assert!(only.weather.is_none() && only.sky.is_some());
        let mut light = Lighting::day_night(0.5, 1.);
        assert!(frame(
            &inputs(WeatherEffects::Off, SkyStyle::Modern, Some(38)),
            &mut light
        )
        .is_none());
        // Owned Classic lighting is never altered.
        let mut owned = inputs(WeatherEffects::Classic, SkyStyle::Modern, Some(102));
        owned.owned_lighting = true;
        let mut light = Lighting::day_night(0.5, 1.);
        let before = format!("{light:?}");
        assert!(frame(&owned, &mut light).unwrap().sky.is_some());
        assert_eq!(format!("{light:?}"), before);
    }
}
