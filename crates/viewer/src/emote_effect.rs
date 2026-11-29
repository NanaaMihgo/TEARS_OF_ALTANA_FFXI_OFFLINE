//! Stage S3u: the props of a routine emote's effects, drawn through the
//! cached effect layers ([`asset_cache::original_emote_effect::Model`]) of
//! the body playing it. One renderer per live prop instance; renderers are
//! kept for reuse and dropped when the body changes.
//!
//! Stage S3v: the routine's particles
//! ([`asset_cache::original_emote_particle::Draw`]) through the cached
//! particle visuals, one pooled renderer per live particle and blend: the
//! blend letter selects the additive, alpha or subtractive pipeline (a
//! darkening particle draws black through the alpha blend, so the
//! destination is scaled by one minus its alpha); camera-facing particles
//! are turned toward the eye on the CPU (source x to screen right, source
//! y to screen down, source z away from the eye, then their own roll and
//! scale); a flip-book visual shows only its current frame (the other
//! frames' triangles collapsed); the texture offset is the renderer's UV
//! translation. Blended triangles keep the renderer's depth order: the
//! particles' draw-order bias remains separate; their depth-write flag is applied.
//!
//! Stage S3w: a morph-mesh particle's renderer gets its visual's targets
//! blended with the particle's normalised weights every frame.
use crate::avatar::EmoteShow;
use asset_cache::character::AnimatedCharacter;
use glam::{Mat4, Vec3};
use renderer::mesh::MeshRenderer;

#[derive(Default)]
pub struct EmoteProps {
    /// The body whose models the pool holds (its address).
    owner: Option<usize>,
    pool: Vec<(usize, MeshRenderer)>,
    particles: ParticlePool,
}

pub use crate::particle_pool::ParticlePool;

impl EmoteProps {
    /// Pose a renderer for every live prop and particle of `show` over the
    /// actor's frame `actor` seen from `eye`; returns them in prop order,
    /// then particle order.
    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        character: &AnimatedCharacter,
        show: &EmoteShow,
        actor: Mat4,
        eye: Vec3,
    ) -> Result<Vec<&mut MeshRenderer>, String> {
        let owner = character as *const AnimatedCharacter as usize;
        if self.owner != Some(owner) {
            self.pool.clear();
            self.particles = ParticlePool::default();
            self.owner = Some(owner);
        }
        let emotes = character.armory().and_then(|a| a.emotes());
        let models = emotes.map(|e| e.models()).unwrap_or(&[]);
        // Assign each live prop a pooled renderer of its model.
        let mut taken = vec![false; self.pool.len()];
        let mut chosen = Vec::with_capacity(show.props.len());
        for &(model, placed, tint) in &show.props {
            let layer = models
                .get(model)
                .ok_or("emote prop without its cached model")?
                .layer();
            let index = match (0..self.pool.len()).find(|&i| !taken[i] && self.pool[i].0 == model) {
                Some(i) => i,
                None => {
                    let mut renderer = MeshRenderer::new_with_cull(device, format, None);
                    renderer.upload_dynamic(device, queue, &layer.mesh);
                    renderer.attach_surface_with_opacity(
                        device,
                        queue,
                        &layer.mesh,
                        &layer.surface,
                        &layer.opacity,
                    )?;
                    renderer.set_surface_blend(crate::world_effect::surface_blend(layer.blend));
                    renderer.set_unlit(layer.unlit);
                    renderer.set_fog_enabled(layer.fog);
                    self.pool.push((model, renderer));
                    taken.push(false);
                    self.pool.len() - 1
                }
            };
            taken[index] = true;
            let renderer = &mut self.pool[index].1;
            renderer.set_model(actor * placed);
            renderer.set_surface_parameters(tint, [0.; 2])?;
            chosen.push(index);
        }
        let visuals = emotes
            .and_then(|e| e.particles())
            .map(|p| p.visuals())
            .unwrap_or(&[]);
        let particles: Vec<_> = show
            .particles
            .iter()
            .map(|draw| {
                let mut world = *draw;
                world.matrix = actor * draw.matrix;
                world
            })
            .collect();
        let mut slots: Vec<Option<&mut MeshRenderer>> =
            self.pool.iter_mut().map(|(_, r)| Some(r)).collect();
        let mut out: Vec<&mut MeshRenderer> =
            chosen.into_iter().filter_map(|i| slots[i].take()).collect();
        out.extend(
            self.particles
                .update(device, queue, format, visuals, &particles, eye)?,
        );
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::particle_pool::facing_matrix;

    #[test]
    fn s3v_facing_turns_source_axes_toward_the_eye() {
        let eye = Vec3::new(0., 1., 5.);
        let centre = Vec3::new(0., 1., 0.);
        let m = facing_matrix(centre, eye, 0., [2., 1., 1.], false, false);
        // Source x to screen right (+x here), source y down, z away.
        assert!(m.transform_vector3(Vec3::X).distance(Vec3::new(2., 0., 0.)) < 1e-5);
        assert!(m.transform_vector3(Vec3::Y).distance(Vec3::NEG_Y) < 1e-5);
        assert!(m.transform_vector3(Vec3::Z).distance(Vec3::NEG_Z) < 1e-5);
        assert!(m.transform_point3(Vec3::ZERO).distance(centre) < 1e-6);
        assert!((m.determinant() - 2.).abs() < 1e-4, "no mirroring");
        // Upright: the vertical stays vertical from above.
        let u = facing_matrix(centre, Vec3::new(0., 6., 5.), 0., [1.; 3], true, false);
        assert!(u.transform_vector3(Vec3::Y).distance(Vec3::NEG_Y) < 1e-5);
        // Roll turns about the view axis.
        let r = facing_matrix(
            centre,
            eye,
            std::f32::consts::FRAC_PI_2,
            [1.; 3],
            false,
            false,
        );
        assert!(r.transform_vector3(Vec3::X).distance(Vec3::NEG_Y) < 1e-5);
        // Stage S3x: scale after the roll stretches along the screen axes.
        let (roll, scale) = (std::f32::consts::FRAC_PI_2, [2., 1., 1.]);
        let before = facing_matrix(centre, eye, roll, scale, false, false);
        let after = facing_matrix(centre, eye, roll, scale, false, true);
        assert!(
            before
                .transform_vector3(Vec3::X)
                .distance(Vec3::new(0., -2., 0.))
                < 1e-5
        );
        assert!(after.transform_vector3(Vec3::X).distance(Vec3::NEG_Y) < 1e-5);
        assert!(
            after
                .transform_vector3(Vec3::Y)
                .distance(Vec3::new(-2., 0., 0.))
                < 1e-5
        );
    }
}
