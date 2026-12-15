//! The point lights of light particles (create kind 0x47) in the viewer's
//! dynamic lighting (Settings > Graphics > Dynamic lighting, an engine
//! enhancement; see `renderer::lighting`).
//!
//! A particle simulation gives its lights in its own space
//! (`Simulation::lights`); each path that runs one converts them to engine
//! world space with the same transform it applies to its particle draws,
//! and adds them here with their generator's name. [`ParticleLights::finish`]
//! picks the frame's lights.
//!
//! Client behaviour: the client keeps one pool of 256 point-light slots,
//! keyed by a four-character name. A zone registers the names its light
//! table lists; a light particle writes, on each draw, into the slot that
//! carries its generator's name (a particle born of a parent element takes
//! the parent's name), and only zone geometry that names a light is lit by
//! it, up to four lights a draw. Light particles of one name therefore share
//! one slot: the last one drawn sets it.
//!
//! The engine keeps the one-light-per-name rule and the pool size, and
//! differs where its own lighting differs (ENGINE):
//! - a particle light lights whatever is near it, with the renderer's own
//!   per-draw choice of lights, whether or not the zone names it (the
//!   client lights only geometry that names the light);
//! - a name the zone's owned light cache already draws (its placed lamps)
//!   is left to the cache, so one light is not drawn twice;
//! - the range is widened by [`crate::dynamic_lighting::RANGE_SCALE`], as
//!   the zone's own lights are;
//! - past the pool, the lights nearest the camera are kept;
//! - a light particle's own name is its generator's, also when it was born
//!   of a parent element.
use asset_cache::original_emote_particle::ParticleLight;
use glam::{Mat4, Vec3};
use renderer::lighting::{DynamicLight, LightKind};

/// The client's point-light pool: the slots the zone's own lights and the
/// light particles share.
pub const POOL: usize = 256;

/// One particle light in engine world space, with its generator's name.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NamedLight {
    pub name: [u8; 4],
    pub light: DynamicLight,
}

/// A particle light moved to engine world space by `to_world` (the
/// transform the path applies to its particle draws). `None` for a light
/// that would not shine (a range or strength not positive, a position not
/// finite).
pub fn to_world(
    name: [u8; 4],
    light: &ParticleLight,
    to_world: Mat4,
    kind: LightKind,
) -> Option<NamedLight> {
    let position = to_world.transform_point3(Vec3::from(light.position));
    let light = DynamicLight {
        position: position.to_array(),
        range: light.range * crate::dynamic_lighting::RANGE_SCALE,
        color: light.colour,
        strength: light.strength,
        kind,
    };
    (light.valid() && light.strength > 0.).then_some(NamedLight { name, light })
}

/// The particle lights of one frame, in the order the paths drew them.
#[derive(Clone, Debug, Default)]
pub struct ParticleLights {
    lights: Vec<NamedLight>,
}

impl ParticleLights {
    pub fn new() -> Self {
        Self::default()
    }

    /// Add `lights` (with their generator's names) of a path whose draws go
    /// to world space through `transform`.
    pub fn add<'a>(
        &mut self,
        lights: impl IntoIterator<Item = ([u8; 4], &'a ParticleLight)>,
        transform: Mat4,
        kind: LightKind,
    ) {
        self.lights.extend(
            lights
                .into_iter()
                .filter_map(|(name, light)| to_world(name, light, transform, kind)),
        );
    }

    pub fn len(&self) -> usize {
        self.lights.len()
    }

    pub fn is_empty(&self) -> bool {
        self.lights.is_empty()
    }

    /// The frame's particle lights: those whose name `zone` (the names the
    /// zone's owned light cache draws) does not hold, one a name (the last
    /// added), at most the pool's slots left beside the zone's lights,
    /// nearest `eye` first past that; in the order they were added.
    pub fn finish(self, zone: &[[u8; 4]], eye: Vec3) -> Vec<DynamicLight> {
        let mut seen = std::collections::BTreeSet::new();
        let mut kept: Vec<NamedLight> = self
            .lights
            .into_iter()
            .rev()
            .filter(|l| !zone.contains(&l.name) && seen.insert(l.name))
            .collect();
        kept.reverse();
        let room = POOL.saturating_sub(zone.len());
        if kept.len() > room {
            let distance = |l: &NamedLight| (Vec3::from(l.light.position) - eye).length_squared();
            let mut order: Vec<usize> = (0..kept.len()).collect();
            order.sort_by(|&a, &b| {
                distance(&kept[a])
                    .total_cmp(&distance(&kept[b]))
                    .then(a.cmp(&b))
            });
            let mut keep = vec![false; kept.len()];
            for &i in &order[..room] {
                keep[i] = true;
            }
            let mut flags = keep.into_iter();
            kept.retain(|_| flags.next().unwrap_or(false));
        }
        kept.into_iter().map(|l| l.light).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn light(position: [f32; 3], strength: f32) -> ParticleLight {
        ParticleLight {
            particle: 1,
            generator: 0,
            position,
            colour: [1., 0.5, 0.25],
            range: 4.,
            strength,
        }
    }
    fn flip() -> Mat4 {
        Mat4::from_scale(Vec3::new(1., -1., 1.))
    }

    #[test]
    fn a_light_moves_to_world_space_like_the_draws() {
        let l = light([1., 2., 3.], 5.);
        let moved = Mat4::from_translation(Vec3::new(10., 0., 0.)) * flip();
        let out = to_world(*b"pl01", &l, moved, LightKind::Local).unwrap();
        assert_eq!(out.name, *b"pl01");
        assert_eq!(out.light.position, [11., -2., 3.]);
        assert_eq!(
            out.light.range,
            4. * crate::dynamic_lighting::RANGE_SCALE,
            "widened as the zone's lights"
        );
        assert_eq!(out.light.color, [1., 0.5, 0.25]);
        assert_eq!(out.light.strength, 5.);
        assert_eq!(out.light.kind, LightKind::Local);
        // The same transform as a draw: its translation lands where the
        // light does.
        let draw = moved * Mat4::from_translation(Vec3::from(l.position));
        assert_eq!(
            draw.transform_point3(Vec3::ZERO).to_array(),
            out.light.position
        );
        // Nothing for a dark or broken light.
        assert!(to_world(*b"pl01", &light([0.; 3], 0.), flip(), LightKind::Local).is_none());
        assert!(to_world(
            *b"pl01",
            &light([f32::NAN; 3], 1.),
            flip(),
            LightKind::Local
        )
        .is_none());
        let mut out = light([0.; 3], 1.);
        out.range = 0.;
        assert!(to_world(*b"pl01", &out, flip(), LightKind::Effect).is_none());
    }

    #[test]
    fn one_light_a_name_and_none_the_zone_draws() {
        let mut lights = ParticleLights::new();
        let (a, b, c) = (
            light([1., 0., 0.], 1.),
            light([2., 0., 0.], 2.),
            light([3., 0., 0.], 3.),
        );
        lights.add(
            [(*b"aaaa", &a), (*b"bbbb", &b), (*b"aaaa", &c)],
            Mat4::IDENTITY,
            LightKind::Effect,
        );
        lights.add([(*b"pl01", &a)], Mat4::IDENTITY, LightKind::Local);
        assert_eq!(lights.len(), 4);
        let out = lights.finish(&[*b"pl01"], Vec3::ZERO);
        // "aaaa" keeps the last one added; "pl01" is the zone's own.
        let positions: Vec<[f32; 3]> = out.iter().map(|l| l.position).collect();
        assert_eq!(positions, [[2., 0., 0.], [3., 0., 0.]]);
        assert_eq!(out[1].strength, 3.);
    }

    #[test]
    fn past_the_pool_the_nearest_lights_stay() {
        let zone: Vec<[u8; 4]> = (0..POOL as u32 - 2).map(|i| i.to_le_bytes()).collect();
        let mut lights = ParticleLights::new();
        let far = light([100., 0., 0.], 1.);
        let near = light([1., 0., 0.], 1.);
        let mid = light([10., 0., 0.], 1.);
        lights.add(
            [(*b"far ", &far), (*b"near", &near), (*b"mid ", &mid)],
            Mat4::IDENTITY,
            LightKind::Effect,
        );
        let out = lights.finish(&zone, Vec3::ZERO);
        let positions: Vec<[f32; 3]> = out.iter().map(|l| l.position).collect();
        // Two slots left: the nearest two, in the order they came.
        assert_eq!(positions, [[1., 0., 0.], [10., 0., 0.]]);
        // A full pool leaves none.
        let full: Vec<[u8; 4]> = (0..POOL as u32).map(|i| i.to_le_bytes()).collect();
        let mut lights = ParticleLights::new();
        lights.add([(*b"near", &near)], Mat4::IDENTITY, LightKind::Effect);
        assert!(lights.finish(&full, Vec3::ZERO).is_empty());
    }
}
