//! re887: dynamic lighting (Settings > Graphics > Dynamic lighting).
//!
//! An engine enhancement, off by default (see [`crate::graphics`]). It adds
//! three things to the ordinary forward passes:
//!
//! * **Point lights.** Up to [`MAX_POINT_LIGHTS`] lights per draw, shaded per
//!   pixel in `mesh.wgsl` with the owned zone-light equation (colour ×
//!   cosine × strength / d², the same one the terrain apparatus path uses),
//!   inside the zone's own display-referred lighting sum so the baked vertex
//!   shading still multiplies it. ENGINE additions: a smooth window toward
//!   the range (no hard circle), a floor on d² (no singular hot spot), a
//!   slight wrap so a light grazing a character still reads, and a global
//!   gain. The scene picks each draw's lights on the CPU: the zone gets the
//!   lights nearest the camera, every lit actor the nearest to itself.
//!   re917: the zone's lights are binned into screen and depth clusters
//!   ([`crate::light_clusters`]), so each zone fragment evaluates only the
//!   lights that can reach it.
//! * **Effect lights.** Additive effect particles marked as emitters are
//!   clustered each frame into at most [`MAX_EFFECT_LIGHTS`] short-lived
//!   lights coloured by the particles themselves (their owned generator
//!   colour times their texture's mean colour).
//! * **Sun and moon.** [`celestial`] gives the direction toward the sun and
//!   the moon for a day phase and moon phase; the viewer feeds it into the
//!   zone's own light rig (keeping the zone's colours) and the shadow map.
use glam::Vec3;

/// Point lights one draw can take (the zone; actors take
/// [`ACTOR_POINT_LIGHTS`]). At most 32: a light cluster's mask is one
/// `u32` (`light_clusters`).
pub const MAX_POINT_LIGHTS: usize = 32;
const _: () = assert!(MAX_POINT_LIGHTS <= 32);
/// Point lights one actor (character, NPC, creature, held model) takes.
pub const ACTOR_POINT_LIGHTS: usize = 8;
/// Clustered effect lights per frame.
pub const MAX_EFFECT_LIGHTS: usize = 8;
/// ENGINE: the smallest squared distance the attenuation divides by (world
/// units²), so a surface touching a light does not blow out.
pub const MIN_DISTANCE_SQUARED: f32 = 1.0;
/// ENGINE: the share of the cosine replaced by a constant (wrap lighting).
pub const WRAP: f32 = 0.15;
/// ENGINE: the overall point-light gain (tuned on captures, re887).
pub const POINT_GAIN: f32 = 0.45;
/// ENGINE: the level the summed point light softly saturates toward
/// ([`soft_cap`]).
pub const POINT_CAP: f32 = 1.6;

/// ENGINE: the shader's hue-preserving soft cap on a draw's summed point
/// light (after [`POINT_GAIN`]): small sums pass almost unchanged, large
/// ones approach [`POINT_CAP`] in their brightest channel, so a wall beside
/// a lamp keeps the lamp's colour instead of clipping to the texture's hue.
pub fn soft_cap(sum: Vec3) -> Vec3 {
    sum / (1. + sum.max_element() / POINT_CAP)
}

/// ENGINE: the camera distance (beyond a light's range) where a zone light
/// starts to fade, and where it is gone.
pub const FADE_START: f32 = 45.;
pub const FADE_END: f32 = 70.;
/// ENGINE: when more lights reach a draw than it can take, the distance
/// (beyond each light's range) over which the farthest ones taken fade to
/// nothing at the first one left out ([`select`]), so a light swapped in
/// or out as the camera moves comes and goes at zero strength.
pub const RANK_FADE: f32 = 15.;
/// ENGINE: [`RANK_FADE`] for an actor's own lights (no distance fade): only
/// a light whose reach ends within this of the actor is dimmed, and its
/// window has already all but faded it there.
pub const ACTOR_RANK_FADE: f32 = 8.;
/// ENGINE: effect particles closer than this merge into one light.
pub const EFFECT_MERGE: f32 = 4.;
/// ENGINE: an effect light's range and peak strength.
pub const EFFECT_RANGE: f32 = 10.;
pub const EFFECT_STRENGTH: f32 = 9.;

/// Where a light comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LightKind {
    /// The scene's own light sources (lamps, torches, braziers, crystals).
    Local,
    /// A spell, weapon skill or other effect.
    Effect,
}

/// One point light in engine world space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DynamicLight {
    pub position: [f32; 3],
    /// Distance beyond which the light adds nothing.
    pub range: f32,
    /// Colour, 1 = the owned 0x80 unit.
    pub color: [f32; 3],
    /// The owned strength (divided by d²).
    pub strength: f32,
    pub kind: LightKind,
}

impl DynamicLight {
    pub fn valid(&self) -> bool {
        self.position
            .iter()
            .chain(&self.color)
            .chain([&self.range, &self.strength])
            .all(|v| v.is_finite())
            && self.range > 0.
            && self.strength >= 0.
            && self.color.iter().all(|c| *c >= 0.)
    }

    /// CPU mirror of the shader's `point_light` term for one light (before
    /// [`POINT_GAIN`]): what the light adds to the lit sum of a surface at
    /// `point` with unit `normal`.
    pub fn contribution(&self, point: Vec3, normal: Vec3) -> Vec3 {
        let d = Vec3::from(self.position) - point;
        let d2 = d.length_squared();
        let r2 = self.range * self.range;
        if d2 >= r2 {
            return Vec3::ZERO;
        }
        let l = d / d2.sqrt().max(1e-4);
        let facing = (normal.dot(l) * (1. - WRAP) + WRAP).max(0.);
        let window = (1. - d2 / r2).clamp(0., 1.);
        Vec3::from(self.color) * facing * window * window * self.strength
            / d2.max(MIN_DISTANCE_SQUARED)
    }
}

/// Pick at most `max` lights for a draw centred at `center` with bounding
/// radius `radius`, nearest first (by distance to the light's sphere). With
/// `fade`, a light's strength fades out between [`FADE_START`] and
/// [`FADE_END`] beyond its range, so lights do not pop at the edge. When
/// more than `max` lights qualify, the lights taken also fade out over
/// [`RANK_FADE`] ([`ACTOR_RANK_FADE`] without `fade`) toward the first
/// light left out (or the edge where one is), so the choice changes
/// only between lights at zero strength (a light never pops in or out as
/// the camera moves among more lamps than a draw can take).
pub fn select(
    lights: &[DynamicLight],
    center: Vec3,
    radius: f32,
    max: usize,
    fade: bool,
    out: &mut Vec<DynamicLight>,
) {
    out.clear();
    let limit = if fade { FADE_END } else { 0. };
    let mut near: Vec<(f32, usize)> = lights
        .iter()
        .enumerate()
        .filter_map(|(i, l)| {
            let gap = (Vec3::from(l.position) - center).length() - l.range - radius;
            (gap < limit).then_some((gap, i))
        })
        .collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    let smooth = |t: f32| t * t * (3. - 2. * t);
    // The first light left out, else the edge a light is left out at: the
    // weight is the same either side of the moment the count drops to
    // `max`.
    let cutoff = near.get(max).map_or(limit, |(gap, _)| *gap);
    let width = if fade { RANK_FADE } else { ACTOR_RANK_FADE };
    for (gap, i) in near.into_iter().take(max) {
        let mut light = lights[i];
        if fade && gap > FADE_START {
            let t = ((gap - FADE_START) / (FADE_END - FADE_START)).clamp(0., 1.);
            light.strength *= 1. - smooth(t);
        }
        light.strength *= smooth(((cutoff - gap) / width).clamp(0., 1.));
        if light.strength > 0. {
            out.push(light);
        }
    }
}

/// ENGINE: a fire light's flicker factor at `seconds` (about 0.85 to 1.1),
/// three incommensurate waves phased by `seed`.
pub fn flicker(seed: u32, seconds: f32) -> f32 {
    let s = (seed % 1024) as f32 * 0.37;
    1. + 0.06 * (7.3 * seconds + s).sin()
        + 0.04 * (13.1 * seconds + 2. * s).sin()
        + 0.03 * (23.7 * seconds + 3. * s).sin()
}

/// A seed for [`flicker`] from a light's position.
pub fn flicker_seed(position: [f32; 3]) -> u32 {
    position.iter().fold(0x9e37_79b9u32, |h, v| {
        (h ^ v.to_bits()).wrapping_mul(0x0100_0193)
    })
}

/// Cluster effect emitters (`(world position, colour × weight)`) into at
/// most [`MAX_EFFECT_LIGHTS`] lights, brightest first.
pub fn cluster_effects(emitters: &[([f32; 3], [f32; 3])]) -> Vec<DynamicLight> {
    cluster_emitters(emitters, 4 * MAX_EFFECT_LIGHTS, MAX_EFFECT_LIGHTS)
}

/// ENGINE: the most lights a zone's own glowing effects (fires, glows) make
/// in one frame. Each draw then takes the nearest of them with the zone's
/// other lights ([`select`]), so a far brazier never takes a near one's
/// place.
pub const MAX_LOCAL_EMITTER_LIGHTS: usize = 128;

/// Cluster a zone's own glowing effects (local emitters) into at most
/// [`MAX_LOCAL_EMITTER_LIGHTS`] lights. Unlike [`cluster_effects`], it keeps
/// every fire of a town rather than the few brightest, so which ones light
/// a draw follows the camera, not their flicker.
pub fn cluster_local_emitters(emitters: &[([f32; 3], [f32; 3])]) -> Vec<DynamicLight> {
    cluster_emitters(emitters, MAX_LOCAL_EMITTER_LIGHTS, MAX_LOCAL_EMITTER_LIGHTS)
}

fn cluster_emitters(
    emitters: &[([f32; 3], [f32; 3])],
    max_clusters: usize,
    max_lights: usize,
) -> Vec<DynamicLight> {
    let mut order: Vec<usize> = (0..emitters.len())
        .filter(|i| {
            let (p, c) = emitters[*i];
            p.iter().chain(&c).all(|v| v.is_finite()) && c.iter().any(|v| *v > 1e-4)
        })
        .collect();
    let weight = |c: [f32; 3]| c[0].max(c[1]).max(c[2]);
    order.sort_by(|a, b| {
        weight(emitters[*b].1)
            .total_cmp(&weight(emitters[*a].1))
            .then(a.cmp(b))
    });
    // (weighted position sum, weight sum, colour sum)
    let mut clusters: Vec<(Vec3, f32, Vec3)> = Vec::new();
    for i in order {
        let (p, c) = emitters[i];
        let (p, c) = (Vec3::from(p), Vec3::from(c));
        let w = c.max_element();
        let full = clusters.len() >= max_clusters;
        match clusters
            .iter_mut()
            .find(|(sum, total, _)| (*sum / *total - p).length() < EFFECT_MERGE)
        {
            Some(cluster) => {
                cluster.0 += p * w;
                cluster.1 += w;
                cluster.2 += c;
            }
            None if !full => clusters.push((p * w, w, c)),
            None => {}
        }
    }
    let mut lights: Vec<DynamicLight> = clusters
        .into_iter()
        .map(|(sum, total, colour)| {
            let peak = colour.max_element();
            DynamicLight {
                position: (sum / total).to_array(),
                range: EFFECT_RANGE,
                color: (colour / peak).to_array(),
                strength: EFFECT_STRENGTH * (1. - (-peak / 2.).exp()),
                kind: LightKind::Effect,
            }
        })
        .collect();
    lights.sort_by(|a, b| b.strength.total_cmp(&a.strength));
    lights.truncate(max_lights);
    lights
}

/// The sun and the moon for one moment (engine world: +X east, +Y up, +Z
/// north).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Celestial {
    /// Unit direction toward the sun (below the horizon at night).
    pub sun: [f32; 3],
    /// Unit direction toward the moon.
    pub moon: [f32; 3],
    /// 0 below the horizon .. 1 once clear of it.
    pub sun_up: f32,
    pub moon_up: f32,
    /// The moon's light, 0.35 (new) .. 1 (full).
    pub moon_light: f32,
}

/// ENGINE: the sky paths' tilt toward the south (a northern latitude): the
/// noon sun stands 60° high in the south, the full moon 65° at midnight.
pub const SUN_TILT: f32 = 30f32.to_radians();
pub const MOON_TILT: f32 = 25f32.to_radians();

fn sky_direction(hour_angle: f32, tilt: f32) -> Vec3 {
    // Rises in the east (+X) at hour angle 0, culminates in the south.
    Vec3::new(
        hour_angle.cos(),
        hour_angle.sin() * tilt.cos(),
        -hour_angle.sin() * tilt.sin(),
    )
    .normalize()
}

fn above(y: f32) -> f32 {
    let t = ((y + 0.05) / 0.2).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

/// The sun and moon at day `phase` (0 = midnight, 0.25 = 06:00 sunrise,
/// 0.5 = noon, 0.75 = 18:00 sunset) for a moon `percent` (0 new .. 100
/// full, the calendar's) that is `waxing` or waning. The moon trails the
/// sun by its elongation: new moon beside the sun, full moon opposite.
pub fn celestial(phase: f32, percent: u8, waxing: bool) -> Celestial {
    let phase = if phase.is_finite() {
        phase.rem_euclid(1.)
    } else {
        0.5
    };
    let hour_angle = std::f32::consts::TAU * (phase - 0.25);
    let p = f32::from(percent.min(100)) / 100.;
    let elongation = std::f32::consts::PI * p;
    let moon_angle = if waxing {
        hour_angle - elongation
    } else {
        hour_angle + elongation
    };
    let sun = sky_direction(hour_angle, SUN_TILT);
    let moon = sky_direction(moon_angle, MOON_TILT);
    Celestial {
        sun: sun.to_array(),
        moon: moon.to_array(),
        sun_up: above(sun.y),
        moon_up: above(moon.y),
        moon_light: 0.35 + 0.65 * p,
    }
}

/// The colours the optional natural light and atmospherics use for one
/// frame (ENGINE): each tint has a luma of 1, so it moves hue, not
/// brightness.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NaturalTints {
    /// The direct light's colour (the sun's, reddened by the air toward the
    /// horizon, or the moon's cool light).
    pub light: [f32; 3],
    /// The sky's fill colour (blue by day, deep blue at night).
    pub sky: [f32; 3],
    /// The light's brightness for the haze glow and the shafts, 0..1: the
    /// sun's by its height, the moon's by its phase.
    pub power: f32,
}

/// ENGINE: the moon's light colour before the luma normalisation.
const MOON_TINT: [f32; 3] = [0.72, 0.86, 1.2];
/// ENGINE: how far each tint moves from white (0 white, 1 the full hue).
const LIGHT_TINT_SHARE: f32 = 0.7;
const SKY_TINT_SHARE: f32 = 0.25;

fn luma(c: Vec3) -> f32 {
    c.dot(Vec3::new(0.2126, 0.7152, 0.0722))
}

/// `c` at luma 1 and `share` of the way from white to its hue (white when
/// it has no light).
fn tint(c: Vec3, share: f32) -> [f32; 3] {
    let l = luma(c);
    if l.is_nan() || l <= 1e-6 || !c.is_finite() {
        return [1.; 3];
    }
    Vec3::ONE.lerp(c / l, share.clamp(0., 1.)).to_array()
}

/// The natural tints when `toward` (the direction of the light the scene's
/// shadows are cast by) is lit by `sky`'s sun or moon.
pub fn natural_tints(toward: [f32; 3], sky: &Celestial) -> NaturalTints {
    let l = Vec3::from(toward).normalize_or(Vec3::Y);
    let sun = Vec3::from(sky.sun);
    let moon = Vec3::from(sky.moon);
    // The scene light is the sun while it is up, else the moon or the
    // point opposite the sun.
    let by_sun = sky.sun_up > 0. && l.dot(sun) >= l.dot(moon);
    let zenith = Vec3::from(crate::atmosphere::ambient_color(sky.sun));
    let sky_tint = tint(zenith, SKY_TINT_SHARE);
    if by_sun {
        let colour = Vec3::from(crate::atmosphere::sun_color(sun.to_array()));
        // A low sun is reddened and weaker: at the horizon about a tenth
        // of the noon sun.
        let noon = luma(Vec3::from(crate::atmosphere::sun_color([0., 1., 0.])));
        let power = (luma(colour) / noon.max(1e-6)).clamp(0., 1.) * sky.sun_up;
        NaturalTints {
            light: tint(colour, LIGHT_TINT_SHARE),
            sky: sky_tint,
            power,
        }
    } else {
        NaturalTints {
            light: tint(Vec3::from(MOON_TINT), LIGHT_TINT_SHARE),
            sky: tint(zenith + Vec3::new(0.002, 0.004, 0.012), SKY_TINT_SHARE),
            power: 0.35 * sky.moon_up * sky.moon_light,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: Vec3, b: Vec3) -> bool {
        (a - b).length() < 1e-4
    }

    #[test]
    fn natural_tints_are_golden_low_white_high_and_cool_at_night() {
        let luma = |c: [f32; 3]| super::luma(Vec3::from(c));
        let at = |phase: f32| {
            let sky = celestial(phase, 100, true);
            let toward = if sky.sun[1] > 0. { sky.sun } else { sky.moon };
            natural_tints(toward, &sky)
        };
        let noon = at(0.5);
        let morning = at(0.27);

        let night = at(0.);
        for t in [noon, morning, night] {
            assert!((luma(t.light) - 1.).abs() < 1e-4, "{t:?}");
            assert!((luma(t.sky) - 1.).abs() < 1e-4, "{t:?}");
            assert!((0.0..=1.).contains(&t.power), "{t:?}");
        }
        // Low sun: warm (red over blue), and weaker than at noon.
        assert!(morning.light[0] > morning.light[2] * 1.2, "{morning:?}");
        assert!(morning.power < noon.power && noon.power > 0.9);
        // Noon is near white; the sky fill is blue; the moon is cool.
        assert!(
            (noon.light[0] - noon.light[2]).abs() < (morning.light[0] - morning.light[2]).abs()
        );
        assert!(noon.sky[2] > noon.sky[0]);
        assert!(night.light[2] > night.light[0] && night.power < 0.4);
        // A new moon gives less light than a full one.
        let dark = celestial(0., 0, true);
        let dim = natural_tints(dark.moon, &dark);
        assert!(dim.power < night.power);
        // Degenerate input stays finite.
        let odd = natural_tints([f32::NAN; 3], &celestial(0.5, 50, true));
        assert!(odd.light.iter().chain(&odd.sky).all(|v| v.is_finite()));
    }

    #[test]
    fn the_sun_rises_east_culminates_south_and_sets_west() {
        let at = |phase| Vec3::from(celestial(phase, 100, true).sun);
        assert!(close(at(0.25), Vec3::X), "06:00 on the east horizon");
        assert!(close(at(0.75), Vec3::NEG_X), "18:00 on the west horizon");
        let noon = at(0.5);
        assert!(noon.y > 0.85 && noon.z < -0.45 && noon.x.abs() < 1e-4);
        assert!((noon.y.asin().to_degrees() - 60.).abs() < 0.01);
        let midnight = at(0.);
        assert!(midnight.y < -0.85);
        // Morning sun in the east, evening in the west, always unit length.
        for i in 0..96 {
            let phase = i as f32 / 96.;
            let sun = at(phase);
            assert!((sun.length() - 1.).abs() < 1e-5);
            if phase > 0.25 && phase < 0.5 {
                assert!(sun.x > 0. && sun.y > 0.);
            }
            if phase > 0.5 && phase < 0.75 {
                assert!(sun.x < 0. && sun.y > 0.);
            }
            assert_eq!(phase > 0.25 && phase < 0.75, sun.y > 0.);
        }
        assert_eq!(celestial(0.5, 0, true).sun_up, 1.);
        assert_eq!(celestial(0.0, 0, true).sun_up, 0.);
        // Out-of-range and non-finite phases wrap or fall back to noon.
        assert!(close(at(1.5), at(0.5)) && close(at(-0.5), at(0.5)));
        assert!(close(at(f32::NAN), at(0.5)));
    }

    #[test]
    fn the_moon_follows_its_phase() {
        let full = celestial(0., 100, true);
        assert!(Vec3::from(full.moon).y > 0.85, "full moon high at midnight");
        assert_eq!(full.moon_light, 1.);
        let new = celestial(0.5, 0, true);
        assert!(close(
            Vec3::from(new.moon),
            sky_direction(std::f32::consts::FRAC_PI_2, MOON_TILT)
        ));
        assert!((new.moon_light - 0.35).abs() < 1e-6);
        assert_eq!(celestial(0., 0, true).moon_up, 0., "no new moon at night");
        // First quarter: highest at 18:00; last quarter: at 06:00.
        let first = Vec3::from(celestial(0.75, 50, true).moon);
        let last = Vec3::from(celestial(0.25, 50, false).moon);
        assert!(first.y > 0.85 && last.y > 0.85);
        assert!(celestial(0.5, 50, true).moon_light > 0.65);
    }

    #[test]
    fn point_light_attenuates_windows_and_selects_nearest() {
        let light = DynamicLight {
            position: [0., 2., 0.],
            range: 6.,
            color: [1.5, 1., 0.25],
            strength: 8.,
            kind: LightKind::Local,
        };
        assert!(light.valid());
        let up = Vec3::Y;
        let at = |x: f32| light.contribution(Vec3::new(x, 0., 0.), up);
        // The owned law near the light (window ~ 1): colour·cos·s/d².
        let near = at(0.);
        let expect = Vec3::from(light.color) * 8. / 4. * (1. - 4. / 36f32).powi(2);
        assert!(close(near, expect));
        assert!(at(1.).x < near.x && at(3.).x < at(1.).x);
        assert_eq!(at(6.), Vec3::ZERO, "outside the range");
        // Facing away still gets the small wrap share; behind past it, none.
        let away = light.contribution(Vec3::ZERO, Vec3::NEG_Y);
        assert_eq!(away, Vec3::ZERO);
        // d² floor: touching the light is finite.
        let touch = light.contribution(Vec3::new(0., 2., 0.), up);
        assert!(touch.is_finite());
        let lights: Vec<DynamicLight> = (0..40)
            .map(|i| DynamicLight {
                position: [i as f32 * 5., 0., 0.],
                ..light
            })
            .collect();
        let mut out = Vec::new();
        select(&lights, Vec3::ZERO, 0., 8, false, &mut out);
        assert_eq!(out.len(), 2, "only lights reaching the point (x 0, 5)");
        select(&lights, Vec3::ZERO, 0., 8, true, &mut out);
        assert_eq!(out.len(), 8, "bounded");
        select(&lights, Vec3::ZERO, 0., MAX_POINT_LIGHTS, true, &mut out);
        assert_eq!(out.len(), 16, "every light within the fade (x 0..=75)");
        assert_eq!(out[0].position, [0., 0., 0.]);
        assert!(out.windows(2).all(|w| w[0].position[0] < w[1].position[0]));
        // Faded with distance beyond the range: full near, partial far.
        select(&lights, Vec3::ZERO, 0., 40, true, &mut out);
        assert!(out.iter().all(|l| l.strength <= 8.));
        assert_eq!(out[0].strength, 8.);
        let far = out.iter().find(|l| l.position[0] == 60.).unwrap();
        assert!(far.strength > 0. && far.strength < 8.);
        assert!(out.iter().all(|l| l.position[0] < 76.));
    }

    /// More lamps than a draw takes: as the camera moves along a street of
    /// them, no light's strength jumps between two nearby positions (the
    /// one swapped in or out is at zero strength).
    #[test]
    fn lights_beyond_the_limit_swap_without_popping() {
        let lights: Vec<DynamicLight> = (0..120)
            .map(|i| DynamicLight {
                position: [i as f32 * 3., 2., if i % 2 == 0 { 4. } else { -4. }],
                range: 12.,
                color: [1., 0.8, 0.5],
                strength: 8.,
                kind: LightKind::Local,
            })
            .collect();
        let strength_at = |x: f32, max: usize, fade: bool| {
            let mut out = Vec::new();
            select(&lights, Vec3::new(x, 1., 0.), 0., max, fade, &mut out);
            assert!(out.len() <= max);
            let mut by_light = vec![0f32; lights.len()];
            for l in &out {
                let i = lights
                    .iter()
                    .position(|k| k.position == l.position)
                    .unwrap();
                by_light[i] = l.strength;
            }
            by_light
        };
        for (max, fade) in [(MAX_POINT_LIGHTS, true), (ACTOR_POINT_LIGHTS, false)] {
            let mut before = strength_at(0., max, fade);
            let mut x = 0.;
            while x < 330. {
                x += 0.05;
                let now = strength_at(x, max, fade);
                let jump = before
                    .iter()
                    .zip(&now)
                    .map(|(a, b)| (a - b).abs())
                    .fold(0., f32::max);
                assert!(jump < 0.1, "a light jumped by {jump} at x {x} (max {max})");
                before = now;
            }
        }
        // Near the camera, lights still shine at full strength.
        let near = strength_at(150., MAX_POINT_LIGHTS, true);
        assert_eq!(near[50], 8.);
    }

    /// A town's fires: every one is kept (not only the brightest few), so
    /// the nearest light the camera, however a far one flickers.
    #[test]
    fn local_emitters_keep_every_fire_of_a_town() {
        let fires: Vec<([f32; 3], [f32; 3])> = (0..40)
            .map(|i| {
                (
                    [i as f32 * 20., 2., 0.],
                    [0.5 + (i % 3) as f32 * 0.1, 0.3, 0.05],
                )
            })
            .collect();
        let lights = cluster_local_emitters(&fires);
        assert_eq!(lights.len(), 40);
        assert!(lights.iter().all(|l| l.kind == LightKind::Effect));
        assert_eq!(cluster_effects(&fires).len(), MAX_EFFECT_LIGHTS);
        let many: Vec<([f32; 3], [f32; 3])> = (0..400)
            .map(|i| ([i as f32 * 20., 2., 0.], [0.5, 0.3, 0.05]))
            .collect();
        assert_eq!(
            cluster_local_emitters(&many).len(),
            MAX_LOCAL_EMITTER_LIGHTS
        );
    }

    #[test]
    fn effect_particles_cluster_into_bounded_lights() {
        assert!(cluster_effects(&[]).is_empty());
        // One spell: a tight cloud of orange particles.
        let mut emitters: Vec<([f32; 3], [f32; 3])> = (0..30)
            .map(|i| ([i as f32 * 0.05, 1., 0.], [0.3, 0.15, 0.02]))
            .collect();
        let one = cluster_effects(&emitters);
        assert_eq!(one.len(), 1);
        let l = one[0];
        assert_eq!(l.kind, LightKind::Effect);
        assert!((l.color[0] - 1.).abs() < 1e-5 && l.color[1] > 0.4 && l.color[2] < 0.1);
        assert!(l.strength > 0.9 * EFFECT_STRENGTH && l.strength <= EFFECT_STRENGTH);
        assert!((l.position[0] - 0.725).abs() < 1e-3);
        // A faint single spark is a faint light.
        let faint = cluster_effects(&[([0.; 3], [0.02, 0.02, 0.05])]);
        assert!(faint[0].strength < 0.3);
        // Many separate effects keep the brightest few.
        emitters = (0..50)
            .map(|i| ([i as f32 * 10., 0., 0.], [0.1 + i as f32 * 0.01, 0.1, 0.1]))
            .collect();
        let many = cluster_effects(&emitters);
        assert_eq!(many.len(), MAX_EFFECT_LIGHTS);
        assert!(many.windows(2).all(|w| w[0].strength >= w[1].strength));
        // Non-finite and black emitters are ignored.
        assert!(cluster_effects(&[([f32::NAN, 0., 0.], [1.; 3]), ([0.; 3], [0.; 3])]).is_empty());
    }

    #[test]
    fn the_soft_cap_keeps_hue_and_bounds_brightness() {
        let small = Vec3::new(0.05, 0.03, 0.01);
        assert!((soft_cap(small) - small).length() < 0.002);
        let hot = Vec3::new(5.3, 3.6, 0.8);
        let capped = soft_cap(hot);
        assert!(capped.max_element() < POINT_CAP);
        assert!(
            (capped.x / capped.y - hot.x / hot.y).abs() < 1e-5,
            "hue kept"
        );
        assert!(soft_cap(hot * 10.).max_element() < POINT_CAP);
        assert_eq!(soft_cap(Vec3::ZERO), Vec3::ZERO);
    }

    #[test]
    fn flicker_stays_near_one() {
        let seed = flicker_seed([12.5, 3., -40.]);
        assert_ne!(seed, flicker_seed([12.5, 3., -40.1]));
        let values: Vec<f32> = (0..600).map(|i| flicker(seed, i as f32 / 60.)).collect();
        assert!(values.iter().all(|v| (0.85..=1.15).contains(v)));
        let spread = values.iter().copied().fold(f32::MIN, f32::max)
            - values.iter().copied().fold(f32::MAX, f32::min);
        assert!(spread > 0.1, "it visibly flickers");
    }
}
