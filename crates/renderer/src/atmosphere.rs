//! Modern sky and weather (re725): the public per-frame contract.
//!
//! **Engine-authored, not reverse engineering.** The original client draws
//! none of this. A scene (root) [`crate::mesh::MeshRenderer`] draws it only
//! while [`crate::mesh::MeshRenderer::set_atmosphere`] holds `Some`; with
//! `None` (the default) the renderer takes exactly its original passes, so
//! every existing capture is byte-identical.
//!
//! * [`ModernSky`]: single-scattering atmosphere (Rayleigh + Mie) following
//!   the sun and moon, and raymarched volumetric clouds whose coverage and
//!   darkness follow the weather. The clouds are drawn into a low-resolution
//!   target with jittered samples blended with the reprojected previous
//!   frame, then upsampled behind the scene; sun/moon discs and stars are
//!   added at full resolution. Cloud shadows darken the ground.
//! * [`ModernWeather`]: GPU rain streaks, snow, wind dust and ground
//!   splashes as procedural instanced quads (no CPU particles), wet-surface
//!   darkening with reflections and rain ripples, lightning flashes (scene,
//!   clouds and a bolt) and exponential weather fog.
//!
//! Every pass reads the scene depth, so a frame with an atmosphere uses the
//! enhancement chain's sampleable scene and depth targets.

use glam::Vec3;

/// The Modern sky's cloud cost. Resolution of the cloud target relative to
/// the frame, primary raymarch steps and light steps.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum CloudQuality {
    /// Quarter resolution, 24 steps, 2 light steps, no detail erosion.
    Low,
    /// Third resolution, 40 steps, 4 light steps, detail erosion.
    #[default]
    Medium,
    /// Half resolution, 64 steps, 5 light steps, detail erosion.
    High,
}

impl CloudQuality {
    pub const ALL: [CloudQuality; 3] = [Self::Low, Self::Medium, Self::High];
    /// `(resolution divisor, primary steps, light steps, detail)`.
    pub fn parameters(self) -> (u32, u32, u32, bool) {
        match self {
            Self::Low => (4, 24, 2, false),
            Self::Medium => (3, 40, 4, true),
            Self::High => (2, 64, 5, true),
        }
    }
}

/// The Modern sky for one frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ModernSky {
    pub quality: CloudQuality,
    /// Cloud cover 0 (clear) .. 1 (overcast).
    pub coverage: f32,
    /// Storm darkness of the clouds 0 .. 1.
    pub darkness: f32,
}

/// Modern weather intensities for one frame, each 0 .. 1.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ModernWeather {
    pub rain: f32,
    pub snow: f32,
    /// Wet ground (darkening, reflections, ripples while it rains).
    pub wetness: f32,
    /// Extra weather fog (mist, fog, storms).
    pub fog: f32,
    /// Wind-blown dust or sand.
    pub dust: f32,
    /// Overcast greying (also tints a Classic sky behind the scene).
    pub overcast: f32,
    /// Lightning flash brightness this frame.
    pub flash: f32,
    /// A visible bolt this frame: `(seed, azimuth radians, strength)`.
    pub bolt: Option<(f32, f32, f32)>,
}

/// Everything the Modern sky and weather passes need for one frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Atmosphere {
    /// `Some` draws the Modern sky behind the scene (the caller drops its
    /// classic sky layers).
    pub sky: Option<ModernSky>,
    /// `Some` draws the Modern weather over the scene.
    pub weather: Option<ModernWeather>,
    /// Animation time in seconds (wind, precipitation, ripples, stars).
    pub time: f32,
    /// Unit direction toward the sun (may be below the horizon).
    pub sun: [f32; 3],
    /// Wind velocity over the ground (x, z), world units per second.
    pub wind: [f32; 2],
    /// Accumulated cloud drift (x, z) in world units.
    pub cloud_offset: [f32; 2],
    /// Weather fog colour (linear). `None` uses the Modern sky horizon, or a
    /// grey for a Classic sky.
    pub fog_color: Option<[f32; 3]>,
}

/// The sun direction for a day phase (0 = midnight, 0.5 = noon), matching
/// the azimuth of [`crate::mesh::Lighting::day_night`].
pub fn sun_direction(phase: f32) -> [f32; 3] {
    let angle = std::f32::consts::TAU * (phase - 0.25);
    Vec3::new(angle.cos(), angle.sin(), 0.25)
        .normalize()
        .to_array()
}

/// The moon: opposite the sun across the sky.
pub fn moon_direction(sun: [f32; 3]) -> [f32; 3] {
    Vec3::new(-sun[0], -sun[1], sun[2]).normalize().to_array()
}

/// Daylight 0..1 from the sun's elevation (smooth through twilight).
pub fn daylight(sun: [f32; 3]) -> f32 {
    let t = ((sun[1] + 0.1) / 0.35).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

/// The exposure applied to the Modern sky's radiance.
pub const EXPOSURE: f32 = 2.2;

const R_PLANET: f32 = 6360.;
const R_ATMOS: f32 = 6420.;
const BETA_R: [f32; 3] = [5.8e-3, 13.5e-3, 33.1e-3];
const BETA_M: f32 = 5e-3;
const H_R: f32 = 8.;
const H_M: f32 = 1.2;

fn sphere_far(o: Vec3, d: Vec3, r: f32) -> f32 {
    let b = o.dot(d);
    let c = o.dot(o) - r * r;
    let h = b * b - c;
    if h < 0. {
        -1.
    } else {
        -b + h.sqrt()
    }
}

fn light_depth(p: Vec3, l: Vec3) -> [f32; 2] {
    let t = sphere_far(p, l, R_ATMOS);
    let dt = t / 4.;
    let mut od = [0.; 2];
    for i in 0..4 {
        let q = p + l * dt * (i as f32 + 0.5);
        let h = q.length() - R_PLANET;
        if h < 0. {
            return [1e6; 2];
        }
        od[0] += (-h / H_R).exp() * dt;
        od[1] += (-h / H_M).exp() * dt;
    }
    od
}

/// The sun's radiance after the atmosphere toward a point 1.5 km up (the
/// cloud layer), as the shader's clouds are lit. Zero below the horizon.
pub fn sun_color(sun: [f32; 3]) -> [f32; 3] {
    let l = Vec3::from(sun).normalize();
    let p = Vec3::new(0., R_PLANET + 1.5, 0.);
    let od = light_depth(p, l);
    let mut out = [0.; 3];
    for (i, out) in out.iter_mut().enumerate() {
        *out = 20. * (-(BETA_R[i] * od[0] + BETA_M * 1.1 * od[1])).exp();
    }
    out
}

/// Single-scattered sky radiance along `d` for light from `l` (the same
/// model as the shader's `scatter`), before exposure.
pub fn scatter(d: [f32; 3], l: [f32; 3], power: f32) -> [f32; 3] {
    let d = Vec3::new(d[0], d[1].max(0.) + 0.002, d[2]).normalize();
    let l = Vec3::from(l).normalize();
    let o = Vec3::new(0., R_PLANET + 0.3, 0.);
    let steps = 12;
    let t = sphere_far(o, d, R_ATMOS);
    let dt = t / steps as f32;
    let mut odv = [0.; 2];
    let mut sr = Vec3::ZERO;
    let mut sm = Vec3::ZERO;
    for i in 0..steps {
        let p = o + d * dt * (i as f32 + 0.5);
        let h = p.length() - R_PLANET;
        let dens = [(-h / H_R).exp() * dt, (-h / H_M).exp() * dt];
        odv[0] += dens[0];
        odv[1] += dens[1];
        let odl = light_depth(p, l);
        let att = Vec3::from_array(std::array::from_fn(|c| {
            (-(BETA_R[c] * (odv[0] + odl[0]) + BETA_M * 1.1 * (odv[1] + odl[1]))).exp()
        }));
        sr += att * dens[0];
        sm += att * dens[1];
    }
    let mu = d.dot(l);
    let pr = 3. / (16. * std::f32::consts::PI) * (1. + mu * mu);
    let g = 0.76f32;
    let pm = 3. / (8. * std::f32::consts::PI) * ((1. - g * g) * (1. + mu * mu))
        / ((2. + g * g) * (1. + g * g - 2. * g * mu).max(1e-4).powf(1.5));
    (power * (sr * Vec3::from(BETA_R) * pr + sm * BETA_M * pm)).to_array()
}

/// The Modern sky's colour near the horizon looking away from the sun,
/// after exposure, greyed by `overcast` and darkened by `darkness`: the fog
/// colour that blends distant terrain into that sky.
pub fn horizon_color(sun: [f32; 3], overcast: f32, darkness: f32) -> [f32; 3] {
    let s = Vec3::from(sun);
    let away = Vec3::new(-s.x, 0., -s.z).try_normalize().unwrap_or(Vec3::X);
    let side = Vec3::new(-s.z, 0., s.x).try_normalize().unwrap_or(Vec3::Z);
    let mut c = Vec3::ZERO;
    for d in [away, side, -side] {
        let d = (d + Vec3::Y * 0.06).normalize();
        c += Vec3::from(scatter(d.to_array(), sun, 20.));
        c += Vec3::from(scatter(d.to_array(), moon_direction(sun), 20. * 0.025));
    }
    c /= 3.;
    c += Vec3::new(0.0025, 0.0035, 0.0075) * (1. - daylight(sun));
    let grey = Vec3::splat(c.dot(Vec3::new(0.2126, 0.7152, 0.0722))) * Vec3::new(0.95, 0.97, 1.);
    let c = c.lerp(grey * (0.8 - 0.45 * darkness), overcast.clamp(0., 1.));
    // A little darker than the sky itself: distant terrain under haze.
    ((Vec3::ONE - (-c * EXPOSURE).exp()) * 0.9).to_array()
}

/// The sky light that fills the clouds' shadowed sides (zenith radiance).
pub fn ambient_color(sun: [f32; 3]) -> [f32; 3] {
    let up = scatter([0., 1., 0.], sun, 20.);
    let moon = scatter([0., 1., 0.], moon_direction(sun), 20. * 0.025);
    std::array::from_fn(|i| (up[i] + moon[i]) * 1.6 + 0.004)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sun_follows_the_day_and_the_sky_is_blue_by_day_and_dark_at_night() {
        let noon = sun_direction(0.5);
        assert!(noon[1] > 0.95, "{noon:?}");
        let midnight = sun_direction(0.0);
        assert!(midnight[1] < -0.95);
        assert!(daylight(noon) > 0.99 && daylight(midnight) == 0.);
        let day = horizon_color(noon, 0., 0.);
        assert!(day[2] > day[0], "a clear noon horizon is bluish: {day:?}");
        assert!(day.iter().all(|c| (0.0..=1.0).contains(c)));
        let night = horizon_color(midnight, 0., 0.);
        assert!(
            night.iter().zip(day).all(|(n, d)| *n < d * 0.25),
            "{night:?}"
        );
        // Overcast greys the horizon; darkness darkens it.
        let grey = horizon_color(noon, 1., 0.);
        assert!((grey[0] - grey[2]).abs() < (day[0] - day[2]).abs());
        let storm = horizon_color(noon, 1., 1.);
        assert!(storm[1] < grey[1]);
        // The sun's light reddens toward the horizon.
        let low = sun_color(sun_direction(0.27));
        let high = sun_color(noon);
        assert!(low[2] / low[0] < high[2] / high[0]);
        assert_eq!(sun_color(midnight), [0.; 3]);
        for q in CloudQuality::ALL {
            let (div, steps, light, _) = q.parameters();
            assert!(div >= 2 && steps >= 24 && light >= 2);
        }
    }
}
