//! Optional graphical enhancements: the public settings contract.
//!
//! These are engine enhancements, not reverse-engineered retail behaviour.
//! Nothing here is drawn by the original client; every effect is authored
//! for this engine and is strictly opt-in.
//!
//! # Contract
//!
//! * [`GraphicsOptions::default()`] is **all off**. With all options off the
//!   renderer takes exactly its original code path: no extra passes, no extra
//!   pipelines, no extra GPU memory, and byte-identical pixels (certification
//!   captures and every existing GPU test rely on this).
//! * A scene (root) [`crate::mesh::MeshRenderer`] owns the options. Apply them
//!   at any time with [`crate::mesh::MeshRenderer::set_graphics_options`]; the
//!   next frame lazily builds (or drops) the pipelines and targets each feature
//!   needs. Options set on an actor renderer are ignored; the scene's apply.
//! * Rim lighting applies only to actors marked with
//!   [`crate::mesh::MeshRenderer::set_rim_lit`] (characters, NPCs, creatures
//!   and what they hold). Every other feature applies to the whole 3D scene;
//!   screen overlays (HUD, nameplates) are composited afterwards, untouched.
//! * The viewer currently reads the initial value from environment variables
//!   (`graphics_options_from_env` in the viewer); a settings menu can replace
//!   that single source without touching the renderer.
//!
//! # Features
//!
//! * `rim_lighting`: an additive Fresnel rim and a faint Blinn-Phong
//!   highlight from the scene light on rim-lit actors, drawn in a
//!   second pass against the stored depth (depth test `Equal`), so cut-out
//!   holes and occluded parts get none. re868: both are coloured and scaled
//!   by the light the actor is lit by (its rig: the zone's ambient and
//!   lights for the hour and weather), fade out in dim scenes, and are
//!   about half their former strength.
//! * `anti_aliasing`: FXAA as a final full-screen pass. MSAA is not offered:
//!   every pipeline in the renderer (meshes, surfaces, fire distortion,
//!   opacity layers) is single-sampled, and a post-process fits that pipeline.
//! * `shadows`: a directional shadow map rendered from the scene light (the
//!   weather sun or moon direction) around the camera, applied in screen space
//!   to everything in the depth buffer. Casters are the scene geometry and
//!   every lit opaque actor; the darkening removes the direct (Lambert) share
//!   of the scene's sun model, so ambient light remains.
//! * `ambient_occlusion`: screen-space ambient occlusion from the depth buffer
//!   (normals reconstructed from depth), blurred and multiplied into colour.
//! * `bloom`: a half-resolution bright pass, separable Gaussian blur and an
//!   additive composite, followed by a highlight-shoulder tone map (identity
//!   below 0.8, smoothly compressing the overshoot that bloom adds).
//!   `bloom_intensity` (percent, re740) scales the composite strength live:
//!   100 % is [`BLOOM_STRENGTH`] (softer than before re740), 0 % adds no glow
//!   and skips the tone map, so the frame matches bloom off.
//! * `local_lights` / `effect_lights` (re887, Settings > Graphics > Dynamic
//!   lighting): point lights shaded per pixel into every lit draw (the zone,
//!   characters, NPCs, creatures), see [`crate::lighting`]. Local lights are
//!   the scene's own list ([`crate::mesh::MeshRenderer::set_dynamic_lights`],
//!   the zone's owned light sources) plus actors marked as local emitters;
//!   effect lights come from actors marked as effect emitters (spell and
//!   weapon-skill particles), clustered each frame. Both are forward
//!   shading inside the ordinary passes: no extra pass, target or pipeline,
//!   and with both off every draw's light count is zero, so the shaders take
//!   exactly their original arithmetic.
//! * `natural_light` (Settings > Graphics > Dynamic lighting > Natural
//!   light): in the post composite, the sun or moon's share of each pixel's
//!   light takes the light's colour (golden for a low sun, white at noon,
//!   cool under the moon, from [`crate::atmosphere::sun_color`]) and the
//!   rest the sky's; faces toward the light are a little brighter and faces
//!   away and undersides a little darker, so the sun's path shows on the
//!   world. Only while a sun or moon is given
//!   ([`crate::mesh::MeshRenderer::set_celestial`]).
//! * `atmospherics` (Dynamic lighting > Atmospherics): in the post
//!   composite, height haze in the zone's fog colour (thicker low down and
//!   far off), brightened toward the sun or moon, and, with shadows on,
//!   light shafts: the haze lit only where the shadow map says the light
//!   reaches.
//! * `materials` (Dynamic lighting > Surface materials): in the lit
//!   textured draws, the texture's own light and dark detail tilts the
//!   surface normal (relief that moves with the light) and a specular
//!   highlight from the scene's lights, glossier on pale, unsaturated
//!   texels (stone, metal) than on dark or strongly coloured ones (soil,
//!   foliage, skin). No extra pass; off, the shaders' arithmetic is the
//!   original.
//!
//! The shadows darken in display values when the scene's light is the
//! owned (display-referred) weather light, as its lit sum is composed: a
//! shadow removes the sun's share of what is shown, not of linear light,
//! which left shadows at about two thirds of their intended depth before.

/// Anti-aliasing mode. MSAA is deliberately not available (see the module
/// documentation); FXAA is a post-process that fits the single-sampled pipeline.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum AntiAliasing {
    #[default]
    Off,
    /// Fast approximate anti-aliasing over the final scene image.
    Fxaa,
}

/// Real-time shadow quality.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum ShadowQuality {
    #[default]
    Off,
    /// 1024² map over a 96-unit square around the camera, 3×3 PCF.
    Low,
    /// 2048² map over a 128-unit square around the camera, 5×5 PCF.
    High,
}

impl ShadowQuality {
    /// `(map size in texels, half extent of the shadowed square in world
    /// units, PCF radius in texels)`; `None` when off.
    pub(crate) fn parameters(self) -> Option<(u32, f32, f32)> {
        match self {
            Self::Off => None,
            Self::Low => Some((1024, 48., 1.)),
            Self::High => Some((2048, 64., 2.)),
        }
    }
}

/// Composite strength of the bloom at 100 % intensity (re740; was 0.55 with
/// a lower bright-pass knee before re740).
pub const BLOOM_STRENGTH: f32 = 0.35;
/// The default bloom intensity, percent.
pub const DEFAULT_BLOOM_INTENSITY: u16 = 100;
/// The highest bloom intensity, percent.
pub const MAX_BLOOM_INTENSITY: u16 = 200;

/// The optional graphical enhancements. The default is all off.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GraphicsOptions {
    pub rim_lighting: bool,
    pub anti_aliasing: AntiAliasing,
    pub shadows: ShadowQuality,
    pub ambient_occlusion: bool,
    /// Bloom plus the tone map that compresses its overshoot.
    pub bloom: bool,
    /// Bloom strength in percent of [`BLOOM_STRENGTH`] (0..=200; re740).
    /// Only used while `bloom` is on; changing it rebuilds nothing.
    pub bloom_intensity: u16,
    /// re887: the scene's local point lights (zone light sources, crystals,
    /// world fires) light nearby surfaces and characters.
    pub local_lights: bool,
    /// re887: spell, weapon-skill and other effect particles briefly light
    /// their surroundings.
    pub effect_lights: bool,
    /// re890: the local (zone and emitter) point lights' strength, percent
    /// of re887's look ([`LIGHT_STRENGTH_RANGE`]). Rebuilds nothing.
    pub light_strength: u16,
    /// re890: every point light's range, percent ([`LIGHT_RANGE_RANGE`]).
    pub light_range: u16,
    /// re890: the effect lights' strength, percent of re887's look.
    pub effect_strength: u16,
    /// re890: how dark the sun and moon shadows get, percent (0..=100).
    pub shadow_strength: u16,
    /// The sun and moon colour the world, and its path shows on it.
    pub natural_light: bool,
    /// Height haze, sun glow through it, and light shafts.
    pub atmospherics: bool,
    /// Texture relief and specular highlights on lit surfaces.
    pub materials: bool,
    /// Bodies of water ripple, reflect the sky and glint in the sun or moon.
    pub water: bool,
}

/// re890: the light strength (local and effect) bounds and default,
/// percent of re887's look: the default is twice it.
pub const LIGHT_STRENGTH_RANGE: (u16, u16) = (50, 400);
pub const DEFAULT_LIGHT_STRENGTH: u16 = 200;
/// re890: the light range bounds and default, percent.
pub const LIGHT_RANGE_RANGE: (u16, u16) = (50, 200);
pub const DEFAULT_LIGHT_RANGE: u16 = 100;
/// re890: the shadow strength default (and maximum), percent.
pub const DEFAULT_SHADOW_STRENGTH: u16 = 100;

impl Default for GraphicsOptions {
    fn default() -> Self {
        Self {
            rim_lighting: false,
            anti_aliasing: AntiAliasing::Off,
            shadows: ShadowQuality::Off,
            ambient_occlusion: false,
            bloom: false,
            bloom_intensity: DEFAULT_BLOOM_INTENSITY,
            local_lights: false,
            effect_lights: false,
            light_strength: DEFAULT_LIGHT_STRENGTH,
            light_range: DEFAULT_LIGHT_RANGE,
            effect_strength: DEFAULT_LIGHT_STRENGTH,
            shadow_strength: DEFAULT_SHADOW_STRENGTH,
            natural_light: false,
            atmospherics: false,
            materials: false,
            water: false,
        }
    }
}

impl GraphicsOptions {
    /// Every feature on at its highest setting.
    pub const ALL: Self = Self {
        rim_lighting: true,
        anti_aliasing: AntiAliasing::Fxaa,
        shadows: ShadowQuality::High,
        ambient_occlusion: true,
        bloom: true,
        bloom_intensity: DEFAULT_BLOOM_INTENSITY,
        local_lights: true,
        effect_lights: true,
        light_strength: DEFAULT_LIGHT_STRENGTH,
        light_range: DEFAULT_LIGHT_RANGE,
        effect_strength: DEFAULT_LIGHT_STRENGTH,
        shadow_strength: DEFAULT_SHADOW_STRENGTH,
        natural_light: true,
        atmospherics: true,
        materials: true,
        water: true,
    };

    /// Whether every feature is off (the original renderer). The bloom
    /// intensity does not count while bloom is off.
    pub fn is_off(&self) -> bool {
        self.features() == Self::default()
    }

    /// These options with the bloom intensity at its default: the part that
    /// decides which pipelines and targets exist.
    pub(crate) fn features(&self) -> Self {
        Self {
            bloom_intensity: DEFAULT_BLOOM_INTENSITY,
            light_strength: DEFAULT_LIGHT_STRENGTH,
            light_range: DEFAULT_LIGHT_RANGE,
            effect_strength: DEFAULT_LIGHT_STRENGTH,
            shadow_strength: DEFAULT_SHADOW_STRENGTH,
            ..*self
        }
    }

    /// re890: the local lights' strength factor (1 = re887's look).
    pub fn local_scale(&self) -> f32 {
        scale(self.light_strength, LIGHT_STRENGTH_RANGE)
    }

    /// re890: the effect lights' strength factor (1 = re887's look).
    pub fn effect_scale(&self) -> f32 {
        scale(self.effect_strength, LIGHT_STRENGTH_RANGE)
    }

    /// re890: every point light's range factor.
    pub fn range_scale(&self) -> f32 {
        scale(self.light_range, LIGHT_RANGE_RANGE)
    }

    /// re890: the shadows' darkness factor, 0..=1.
    pub fn shadow_scale(&self) -> f32 {
        f32::from(self.shadow_strength.min(DEFAULT_SHADOW_STRENGTH)) / 100.
    }

    /// The composite strength of the bloom: 0 when off, else
    /// [`BLOOM_STRENGTH`] scaled by the intensity (clamped to 0..=200 %).
    pub fn bloom_strength(&self) -> f32 {
        if !self.bloom {
            return 0.;
        }
        BLOOM_STRENGTH * f32::from(self.bloom_intensity.min(MAX_BLOOM_INTENSITY)) / 100.
    }

    /// re887: whether any dynamic point light can be drawn.
    pub fn point_lights(&self) -> bool {
        self.local_lights || self.effect_lights
    }

    /// Whether the post chain reads the surfaces' own normals (the
    /// occlusion, the shadows and the natural light do).
    pub(crate) fn needs_normals(&self) -> bool {
        self.ambient_occlusion || self.shadows != ShadowQuality::Off || self.natural_light
    }

    /// Whether a full-screen post chain (and its scene-sized targets) is needed.
    pub(crate) fn needs_post(&self) -> bool {
        self.anti_aliasing != AntiAliasing::Off
            || self.shadows != ShadowQuality::Off
            || self.ambient_occlusion
            || self.bloom
            || self.natural_light
            || self.atmospherics
    }
}

/// A percent clamped into `range`, as a factor.
fn scale(percent: u16, range: (u16, u16)) -> f32 {
    f32::from(percent.clamp(range.0, range.1)) / 100.
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn light_scales_default_to_twice_re887_and_clamp() {
        let d = GraphicsOptions::default();
        assert_eq!((d.local_scale(), d.effect_scale()), (2., 2.));
        assert_eq!((d.range_scale(), d.shadow_scale()), (1., 1.));
        let low = GraphicsOptions {
            light_strength: 0,
            light_range: 999,
            effect_strength: 999,
            shadow_strength: 300,
            ..d
        };
        assert_eq!((low.local_scale(), low.effect_scale()), (0.5, 4.));
        assert_eq!((low.range_scale(), low.shadow_scale()), (2., 1.));
        assert!(low.is_off(), "the scales alone turn nothing on");
        let none = GraphicsOptions {
            shadow_strength: 0,
            ..d
        };
        assert_eq!(none.shadow_scale(), 0.);
    }

    #[test]
    fn default_graphics_options_are_all_off() {
        let options = GraphicsOptions::default();
        assert!(options.is_off());
        assert!(!options.needs_post());
        assert!(!options.rim_lighting && !options.ambient_occlusion && !options.bloom);
        assert_eq!(options.anti_aliasing, AntiAliasing::Off);
        assert_eq!(options.shadows, ShadowQuality::Off);
        assert!(!GraphicsOptions::ALL.is_off() && GraphicsOptions::ALL.needs_post());
        let rim = GraphicsOptions {
            rim_lighting: true,
            ..Default::default()
        };
        assert!(!rim.is_off() && !rim.needs_post());
        // re887: point lights are forward shading, no post chain.
        let lights = GraphicsOptions {
            local_lights: true,
            ..Default::default()
        };
        assert!(!lights.is_off() && !lights.needs_post() && lights.point_lights());
        assert!(!options.point_lights());
        // Natural light and atmospherics are composite work; materials are
        // forward shading.
        for (natural_light, atmospherics, materials, post) in [
            (true, false, false, true),
            (false, true, false, true),
            (false, false, true, false),
        ] {
            let o = GraphicsOptions {
                natural_light,
                atmospherics,
                materials,
                ..Default::default()
            };
            assert!(!o.is_off());
            assert_eq!(o.needs_post(), post, "{o:?}");
        }
    }

    #[test]
    fn bloom_intensity_scales_the_strength_and_only_counts_with_bloom_on() {
        let off = GraphicsOptions::default();
        assert_eq!(off.bloom_intensity, DEFAULT_BLOOM_INTENSITY);
        assert_eq!(off.bloom_strength(), 0.);
        // The intensity alone never turns anything on.
        let quiet = GraphicsOptions {
            bloom_intensity: 50,
            ..off
        };
        assert!(quiet.is_off() && !quiet.needs_post());
        assert_eq!(quiet.bloom_strength(), 0.);
        let at = |bloom_intensity| GraphicsOptions {
            bloom: true,
            bloom_intensity,
            ..off
        };
        assert_eq!(at(100).bloom_strength(), BLOOM_STRENGTH);
        assert_eq!(at(0).bloom_strength(), 0.);
        assert!((at(50).bloom_strength() - BLOOM_STRENGTH / 2.).abs() < 1e-6);
        assert!((at(200).bloom_strength() - 2. * BLOOM_STRENGTH).abs() < 1e-6);
        assert_eq!(at(999).bloom_strength(), at(200).bloom_strength());
        // re740's default is clearly softer than the pre-re740 0.55.
        const { assert!(BLOOM_STRENGTH < 0.55 * 0.7) };
        assert_eq!(at(30).features(), at(170).features());
    }
}
