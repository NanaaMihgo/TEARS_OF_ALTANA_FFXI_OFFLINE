//! The single source of the optional graphical enhancements' initial value
//! (see `renderer::graphics` for the contract; all off by default). These are
//! engine enhancements, not reverse-engineered retail behaviour.
//!
//! Since re695 interactive play takes the value from the Settings window's
//! Graphics page (`viewer::settings::GraphicsSettings::adapter`), and each
//! `FFXI_GFX_*` variable that is set overrides its own feature
//! ([`with_env_overrides`], for testing). Verification routes never load
//! settings and keep [`graphics_options_from_env`]. The frame loop hands
//! `App::graphics` to `MeshRenderer::set_graphics_options` every frame.
//!
//! | Variable           | Values                | Effect                       |
//! |--------------------|-----------------------|------------------------------|
//! | `FFXI_GFX_RIM`     | `1`                   | rim lighting on actors       |
//! | `FFXI_GFX_AA`      | `fxaa` (`msaa4`)      | anti-aliasing                |
//! | `FFXI_GFX_SHADOWS` | `low`, `high`         | sun/moon shadow map          |
//! | `FFXI_GFX_SSAO`    | `1`                   | screen-space ambient occlusion |
//! | `FFXI_GFX_BLOOM`   | `1`                   | bloom and tone mapping       |
//! | `FFXI_GFX_BLOOM_INTENSITY` | `0`..`200`    | bloom strength, percent (re740) |
//! | `FFXI_GFX_LOCAL_LIGHTS` | `1`              | zone light sources (re887)   |
//! | `FFXI_GFX_EFFECT_LIGHTS` | `1`             | effect lights (re887)        |
//! | `FFXI_GFX_SUN_MOON` | `1`                  | sun and moon direction (re887) |
//! | `FFXI_GFX_NATURAL_LIGHT` | `1`            | sun and moon colour and path on the world |
//! | `FFXI_GFX_ATMOSPHERICS` | `1`              | height haze, sun glow, light shafts |
//! | `FFXI_GFX_MATERIALS` | `1`                 | texture relief and specular highlights |
//! | `FFXI_GFX_WATER`     | `1`                 | water ripples, sky reflection and glints |
//!
//! Anything else (unset, `0`, unknown words) leaves that feature off; an
//! unparsable intensity keeps the base (100 % by default) and values over
//! 200 are clamped.
//! `msaa4` is accepted but served by FXAA: the renderer's pipelines are
//! single-sampled, so MSAA is not available.

use renderer::{AntiAliasing, GraphicsOptions, ShadowQuality};
use viewer::settings::{AtmosphereSettings, CloudQuality, SkyStyle, WeatherEffects};

/// re725: `base` (the Settings window's weather and sky) with
/// `FFXI_GFX_WEATHER` (`off`/`classic`/`modern`), `FFXI_GFX_SKY`
/// (`classic`/`modern`) and `FFXI_GFX_CLOUDS` (`low`/`medium`/`high`)
/// overriding their own choice when set (for testing). Unknown words keep
/// the base. Launchers set none of them.
pub fn atmosphere_with_env_overrides(base: AtmosphereSettings) -> AtmosphereSettings {
    atmosphere_overrides_from(base, |name| std::env::var(name).ok())
}

fn atmosphere_overrides_from(
    base: AtmosphereSettings,
    var: impl Fn(&str) -> Option<String>,
) -> AtmosphereSettings {
    let value = |name| var(name).map(|v| v.trim().to_ascii_lowercase());
    AtmosphereSettings {
        weather: match value("FFXI_GFX_WEATHER").as_deref() {
            Some("off") => WeatherEffects::Off,
            Some("classic") => WeatherEffects::Classic,
            Some("modern") => WeatherEffects::Modern,
            _ => base.weather,
        },
        sky: match value("FFXI_GFX_SKY").as_deref() {
            Some("classic") => SkyStyle::Classic,
            Some("modern") => SkyStyle::Modern,
            _ => base.sky,
        },
        clouds: match value("FFXI_GFX_CLOUDS").as_deref() {
            Some("low") => CloudQuality::Low,
            Some("medium") => CloudQuality::Medium,
            Some("high") => CloudQuality::High,
            _ => base.clouds,
        },
        // re786: for before/after captures.
        baked_shading: match value("FFXI_GFX_BAKED_SHADING").as_deref() {
            Some("off" | "0" | "false") => false,
            Some("on" | "1" | "true") => true,
            _ => base.baked_shading,
        },
    }
}

/// The initial graphics options from the `FFXI_GFX_*` environment variables.
pub fn graphics_options_from_env() -> GraphicsOptions {
    graphics_options_from(|name| std::env::var(name).ok())
}

fn graphics_options_from(var: impl Fn(&str) -> Option<String>) -> GraphicsOptions {
    overrides_from(GraphicsOptions::default(), var)
}

/// `base` (the Settings window's choice) with each `FFXI_GFX_*` variable that
/// is set overriding its own feature. With none set, `base` is unchanged.
pub fn with_env_overrides(base: GraphicsOptions) -> GraphicsOptions {
    overrides_from(base, |name| std::env::var(name).ok())
}

fn overrides_from(base: GraphicsOptions, var: impl Fn(&str) -> Option<String>) -> GraphicsOptions {
    let value = |name| var(name).map(|v| v.trim().to_ascii_lowercase());
    let on = |name, base: bool| value(name).map_or(base, |v| v == "1" || v == "on" || v == "true");
    let percent = |name, base: u16| {
        value(name)
            .and_then(|v| v.trim_end_matches('%').parse::<u16>().ok())
            .unwrap_or(base)
    };
    let anti_aliasing = match value("FFXI_GFX_AA").as_deref() {
        None => base.anti_aliasing,
        Some("fxaa") => AntiAliasing::Fxaa,
        Some("msaa4") | Some("msaa") => {
            log::warn!("FFXI_GFX_AA=msaa4: MSAA is not available; using FXAA");
            AntiAliasing::Fxaa
        }
        Some(_) => AntiAliasing::Off,
    };
    let shadows = match value("FFXI_GFX_SHADOWS").as_deref() {
        None => base.shadows,
        Some("low") => ShadowQuality::Low,
        Some("high") => ShadowQuality::High,
        Some(_) => ShadowQuality::Off,
    };
    GraphicsOptions {
        rim_lighting: on("FFXI_GFX_RIM", base.rim_lighting),
        anti_aliasing,
        shadows,
        ambient_occlusion: on("FFXI_GFX_SSAO", base.ambient_occlusion),
        bloom: on("FFXI_GFX_BLOOM", base.bloom),
        bloom_intensity: value("FFXI_GFX_BLOOM_INTENSITY")
            .and_then(|v| v.trim_end_matches('%').parse::<u16>().ok())
            .map_or(base.bloom_intensity, |v| {
                v.min(renderer::MAX_BLOOM_INTENSITY)
            }),
        local_lights: on("FFXI_GFX_LOCAL_LIGHTS", base.local_lights),
        effect_lights: on("FFXI_GFX_EFFECT_LIGHTS", base.effect_lights),
        // re890: percents ("250" or "250%"), clamped by the renderer.
        light_strength: percent("FFXI_GFX_LIGHT_STRENGTH", base.light_strength),
        light_range: percent("FFXI_GFX_LIGHT_RANGE", base.light_range),
        effect_strength: percent("FFXI_GFX_EFFECT_STRENGTH", base.effect_strength),
        shadow_strength: percent("FFXI_GFX_SHADOW_STRENGTH", base.shadow_strength),
        natural_light: on("FFXI_GFX_NATURAL_LIGHT", base.natural_light),
        atmospherics: on("FFXI_GFX_ATMOSPHERICS", base.atmospherics),
        materials: on("FFXI_GFX_MATERIALS", base.materials),
        water: on("FFXI_GFX_WATER", base.water),
    }
}

/// re887: the sun and moon direction (Settings > Graphics > Dynamic
/// lighting), with `FFXI_GFX_SUN_MOON` overriding it when set.
pub fn sun_moon_with_env_override(base: bool) -> bool {
    sun_moon_from(base, |name| std::env::var(name).ok())
}

fn sun_moon_from(base: bool, var: impl Fn(&str) -> Option<String>) -> bool {
    switch_from("FFXI_GFX_SUN_MOON", base, var)
}

/// re890: the ENGINE lamp lights (Settings > Graphics > Dynamic lighting >
/// Lamp lights), with `FFXI_GFX_ENGINE_LIGHTS` overriding it when set.
pub fn engine_lights_with_env_override(base: bool) -> bool {
    switch_from("FFXI_GFX_ENGINE_LIGHTS", base, |name| {
        std::env::var(name).ok()
    })
}

fn switch_from(name: &str, base: bool, var: impl Fn(&str) -> Option<String>) -> bool {
    var(name)
        .map(|v| v.trim().to_ascii_lowercase())
        .map_or(base, |v| v == "1" || v == "on" || v == "true")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dynamic_lighting_variables_override_their_own_part() {
        let none = |_: &str| None::<String>;
        assert!(!sun_moon_from(false, none) && sun_moon_from(true, none));
        assert!(sun_moon_from(false, |_| Some("1".into())));
        assert!(!sun_moon_from(true, |_| Some("0".into())));
        let lamps = |v: &'static str| {
            move |name: &str| (name == "FFXI_GFX_ENGINE_LIGHTS").then(|| v.to_string())
        };
        assert!(!switch_from("FFXI_GFX_ENGINE_LIGHTS", true, lamps("off")));
        assert!(switch_from("FFXI_GFX_ENGINE_LIGHTS", false, lamps("on")));
        assert!(switch_from("FFXI_GFX_ENGINE_LIGHTS", true, none));
        let lit = graphics_options_from(|name| {
            (name == "FFXI_GFX_LOCAL_LIGHTS").then(|| "on".to_string())
        });
        assert!(lit.local_lights && !lit.effect_lights && lit.shadows == ShadowQuality::Off);
        let fx = graphics_options_from(|name| {
            (name == "FFXI_GFX_EFFECT_LIGHTS").then(|| "1".to_string())
        });
        assert!(fx.effect_lights && !fx.local_lights);
        // re890: the strengths, as percents.
        let tuned = graphics_options_from(|name| match name {
            "FFXI_GFX_LIGHT_STRENGTH" => Some("400".into()),
            "FFXI_GFX_LIGHT_RANGE" => Some("150%".into()),
            "FFXI_GFX_SHADOW_STRENGTH" => Some("0".into()),
            "FFXI_GFX_EFFECT_STRENGTH" => Some("x".into()),
            _ => None,
        });
        assert_eq!(tuned.local_scale(), 4.);
        assert_eq!(tuned.range_scale(), 1.5);
        assert_eq!(tuned.shadow_scale(), 0.);
        assert_eq!(tuned.effect_strength, renderer::DEFAULT_LIGHT_STRENGTH);
        let looks = graphics_options_from(|name| match name {
            "FFXI_GFX_NATURAL_LIGHT" | "FFXI_GFX_ATMOSPHERICS" => Some("1".into()),
            "FFXI_GFX_MATERIALS" => Some("on".into()),
            _ => None,
        });
        assert!(looks.natural_light && looks.atmospherics && looks.materials);
        assert!(!looks.local_lights && looks.shadows == ShadowQuality::Off);
        assert!(graphics_options_from(none).is_off());
    }

    fn parse(vars: &[(&str, &str)]) -> GraphicsOptions {
        graphics_options_from(|name| {
            vars.iter()
                .find(|(k, _)| *k == name)
                .map(|(_, v)| v.to_string())
        })
    }

    #[test]
    fn graphics_environment_defaults_off_and_parses_each_feature() {
        assert!(parse(&[]).is_off());
        assert!(parse(&[
            ("FFXI_GFX_RIM", "0"),
            ("FFXI_GFX_AA", "none"),
            ("FFXI_GFX_SHADOWS", "ultra"),
            ("FFXI_GFX_SSAO", ""),
            ("FFXI_GFX_BLOOM", "no"),
        ])
        .is_off());
        assert_eq!(
            parse(&[
                ("FFXI_GFX_RIM", "1"),
                ("FFXI_GFX_AA", "FXAA"),
                ("FFXI_GFX_SHADOWS", "high"),
                ("FFXI_GFX_SSAO", "1"),
                ("FFXI_GFX_BLOOM", "1"),
                ("FFXI_GFX_LOCAL_LIGHTS", "1"),
                ("FFXI_GFX_EFFECT_LIGHTS", "1"),
                ("FFXI_GFX_NATURAL_LIGHT", "1"),
                ("FFXI_GFX_ATMOSPHERICS", "1"),
                ("FFXI_GFX_MATERIALS", "1"),
                ("FFXI_GFX_WATER", "1"),
            ]),
            GraphicsOptions::ALL
        );
        assert_eq!(
            parse(&[("FFXI_GFX_AA", "msaa4")]).anti_aliasing,
            AntiAliasing::Fxaa
        );
        assert_eq!(
            parse(&[("FFXI_GFX_SHADOWS", "low")]).shadows,
            ShadowQuality::Low
        );
        // re740: the bloom intensity, percent; alone it turns nothing on.
        assert_eq!(parse(&[]).bloom_intensity, 100);
        let soft = parse(&[("FFXI_GFX_BLOOM", "1"), ("FFXI_GFX_BLOOM_INTENSITY", "50")]);
        assert!(soft.bloom && soft.bloom_intensity == 50);
        assert!(parse(&[("FFXI_GFX_BLOOM_INTENSITY", "150")]).is_off());
        assert_eq!(
            parse(&[("FFXI_GFX_BLOOM_INTENSITY", "900")]).bloom_intensity,
            200
        );
        assert_eq!(
            parse(&[("FFXI_GFX_BLOOM_INTENSITY", "loud")]).bloom_intensity,
            100
        );
    }

    #[test]
    fn weather_and_sky_environment_overrides_apply_only_when_set() {
        let vars = |vars: &'static [(&'static str, &'static str)]| {
            move |name: &str| {
                vars.iter()
                    .find(|(k, _)| *k == name)
                    .map(|(_, v)| v.to_string())
            }
        };
        let base = AtmosphereSettings::default();
        assert_eq!(atmosphere_overrides_from(base, vars(&[])), base);
        let all = atmosphere_overrides_from(
            base,
            vars(&[
                ("FFXI_GFX_WEATHER", "Modern"),
                ("FFXI_GFX_SKY", "modern"),
                ("FFXI_GFX_CLOUDS", "high"),
            ]),
        );
        assert_eq!(
            all,
            AtmosphereSettings {
                weather: WeatherEffects::Modern,
                sky: SkyStyle::Modern,
                clouds: CloudQuality::High,
                baked_shading: true,
            }
        );
        // re786: baked shading off for before/after captures.
        let flat = atmosphere_overrides_from(base, vars(&[("FFXI_GFX_BAKED_SHADING", "off")]));
        assert!(!flat.baked_shading);
        assert!(
            atmosphere_overrides_from(flat, vars(&[("FFXI_GFX_BAKED_SHADING", "On")]))
                .baked_shading
        );
        assert!(
            !atmosphere_overrides_from(flat, vars(&[("FFXI_GFX_BAKED_SHADING", "x")]))
                .baked_shading
        );
        let kept = atmosphere_overrides_from(
            all,
            vars(&[("FFXI_GFX_WEATHER", "classic"), ("FFXI_GFX_SKY", "ultra")]),
        );
        assert_eq!(kept.weather, WeatherEffects::Classic);
        assert_eq!(kept.sky, SkyStyle::Modern, "unknown words keep the choice");
    }

    #[test]
    fn set_environment_variables_override_only_their_own_settings_feature() {
        let vars = |vars: &'static [(&'static str, &'static str)]| {
            move |name: &str| {
                vars.iter()
                    .find(|(k, _)| *k == name)
                    .map(|(_, v)| v.to_string())
            }
        };
        // Nothing set: the settings' choice, all off stays all off.
        assert!(overrides_from(GraphicsOptions::default(), vars(&[])).is_off());
        assert_eq!(
            overrides_from(GraphicsOptions::ALL, vars(&[])),
            GraphicsOptions::ALL
        );
        // A set variable wins for its feature only, on or off.
        let o = overrides_from(
            GraphicsOptions::ALL,
            vars(&[("FFXI_GFX_BLOOM", "0"), ("FFXI_GFX_AA", "none")]),
        );
        assert!(!o.bloom && o.anti_aliasing == AntiAliasing::Off);
        assert!(o.rim_lighting && o.ambient_occlusion && o.shadows == ShadowQuality::High);
        let o = overrides_from(
            GraphicsOptions::default(),
            vars(&[("FFXI_GFX_SHADOWS", "low")]),
        );
        assert_eq!(
            o,
            GraphicsOptions {
                shadows: ShadowQuality::Low,
                ..GraphicsOptions::default()
            }
        );
    }
}
