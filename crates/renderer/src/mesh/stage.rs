//! re902: a foreground stage. Actors drawn after a frame's overlays, with
//! their own camera, into a cleared depth buffer of their own: the lobby's
//! character model stands over the scenery and the menus without either
//! occluding it or being lit by them. The stage root draws no geometry; it
//! owns the stage's depth, its optional rim pass (its graphics options; only
//! rim lighting applies) and the light its actors fall back to.
use super::*;

/// What a frame draws on its stage (see the module documentation).
pub struct Stage<'a> {
    /// The stage root: depth, rim and fallback light.
    pub root: &'a mut MeshRenderer,
    /// The stage camera (view-projection, eye).
    pub camera: (Mat4, Vec3),
    pub actors: Vec<&'a mut MeshRenderer>,
}

impl MeshRenderer {
    /// Encode the stage `actors` over `color` (loaded, not cleared) with
    /// `camera`, against this root's own cleared depth, then their rim pass
    /// when this root's graphics options ask for rim lighting.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn encode_stage(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        color: &wgpu::TextureView,
        size: (u32, u32),
        camera: (Mat4, Vec3),
        actors: &mut [&mut Self],
    ) {
        if actors.is_empty() || size.0 == 0 || size.1 == 0 {
            return;
        }
        if !self.depth.as_ref().is_some_and(|(_, s)| *s == size) {
            self.depth = Some((offscreen::depth_view(device, size.0, size.1), size));
        }
        // Only the rim pass of the enhancements applies to a stage.
        let rim_only = crate::graphics::GraphicsOptions {
            rim_lighting: self.graphics.rim_lighting,
            ..Default::default()
        };
        if self.graphics != rim_only {
            self.graphics = rim_only;
        }
        self.sync_enhancements(device, size, actors.len());
        for actor in actors.iter_mut() {
            let vp = actor.frame_view_proj(camera.0, size);
            actor.prepare_view(vp);
            actor.flush_dynamic(queue);
            actor.write_globals(queue, &self.actor_globals(actor, vp, camera.1));
        }
        self.prepare_view(camera.0);
        self.flush_dynamic(queue);
        let depth = &self.depth.as_ref().unwrap().0;
        let drawn: Vec<&Self> = actors
            .iter()
            .map(|a| &**a)
            .filter(|a| a.layer_opacity > 0.)
            .collect();
        self.encode_pass(
            encoder,
            queue,
            &drawn,
            (color, wgpu::LoadOp::Load),
            (depth, wgpu::LoadOp::Clear(1.0), wgpu::StoreOp::Store),
            None,
        );
        if let Some(rim) = self.enhancements.as_ref().and_then(|e| e.rim.as_ref()) {
            rim.encode(encoder, color, depth, actors);
        }
    }

    /// Surface path: this frame (scene, `actors`, `overlays`), then the
    /// `stage` over everything (see [`Stage`]).
    pub fn render_with_actors_overlays_and_stage(
        &mut self,
        ctx: &GpuContext,
        camera: (Mat4, Vec3),
        actors: &mut [&mut Self],
        overlays: &[&OverlayRenderer],
        stage: Option<Stage<'_>>,
    ) {
        self.render_scene_staged(ctx, camera.0, camera.1, actors, overlays, false, stage);
    }

    /// Offscreen [`Self::render_with_actors_overlays_and_stage`].
    #[allow(clippy::too_many_arguments)]
    pub fn render_offscreen_with_overlays_and_stage(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        camera: (Mat4, Vec3),
        size: (u32, u32),
        actors: &mut [&mut Self],
        overlays: &[&OverlayRenderer],
        stage: Option<Stage<'_>>,
    ) -> OffscreenFrame {
        self.render_offscreen_scene_staged(device, queue, camera, size, actors, overlays, stage)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Headless;

    /// A unit quad (±1 in x/y at z = 0), unlit, of one vertex colour.
    fn quad(gpu: &Headless, colour: [f32; 3]) -> MeshRenderer {
        let mut mesh = MeshData::new();
        for (x, y) in [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)] {
            mesh.vertices
                .push(MeshVertex::new([x, y, 0.], [0., 0., 1.], colour));
        }
        mesh.indices.extend([0, 1, 2, 0, 2, 3]);
        let mut r =
            MeshRenderer::new_with_cull(&gpu.device, wgpu::TextureFormat::Rgba8UnormSrgb, None);
        r.upload(&gpu.device, &gpu.queue, &mesh);
        r.set_unlit(true);
        r
    }

    #[test]
    fn a_stage_draws_over_the_overlays_with_its_own_camera_and_depth() {
        let Some(gpu) = Headless::new() else { return };
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let size = (64, 48);
        // The scene: a grey quad right in front of its camera, filling the
        // frame (its depth is near everywhere).
        let mut world = quad(&gpu, [0.5; 3]);
        let eye = Vec3::new(0., 0., 0.5);
        let aspect = size.0 as f32 / size.1 as f32;
        let vp = Mat4::perspective_rh(1.2, aspect, 0.05, 100.)
            * Mat4::look_at_rh(eye, Vec3::ZERO, Vec3::Y);
        // An opaque blue overlay over the left half.
        let mut overlay = OverlayRenderer::new(&gpu.device, format);
        let mut pixels = vec![0u8; (size.0 * size.1 * 4) as usize];
        for (i, p) in pixels.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            if (i as u32 % size.0) < size.0 / 2 {
                p.copy_from_slice(&[0, 0, 255, 255]);
            }
        }
        overlay
            .upload(&gpu.device, &gpu.queue, size, &pixels)
            .unwrap();
        // The stage: a red quad far from its own camera (its depth would
        // lose to the scene's), centred.
        let mut root = MeshRenderer::new(&gpu.device, format);
        let mut figure = quad(&gpu, [1., 0., 0.]);
        figure.set_model(Mat4::from_scale(Vec3::splat(8.)));
        let stage_eye = Vec3::new(0., 0., 80.);
        let stage_vp = Mat4::perspective_rh(0.5, aspect, 1., 200.)
            * Mat4::look_at_rh(stage_eye, Vec3::ZERO, Vec3::Y);
        let frame = world.render_offscreen_with_overlays_and_stage(
            &gpu.device,
            &gpu.queue,
            (vp, eye),
            size,
            &mut [],
            &[&overlay],
            Some(Stage {
                root: &mut root,
                camera: (stage_vp, stage_eye),
                actors: vec![&mut figure],
            }),
        );
        let red = |[r, g, b, _]: [u8; 4]| r > 200 && g < 40 && b < 40;
        // The centre is red, over the overlay and the near scene alike.
        assert!(red(frame.pixel(32, 24)), "{:?}", frame.pixel(32, 24));
        assert!(red(frame.pixel(30, 24)), "{:?}", frame.pixel(30, 24));
        // The corners keep the overlay (left) and the scene (right).
        assert!(frame.pixel(1, 1)[2] > 200, "overlay kept");
        let [r, g, b, _] = frame.pixel(62, 1);
        assert!(
            r > 80 && r < 220 && r.abs_diff(g) < 8 && r.abs_diff(b) < 8,
            "scene kept {r} {g} {b}"
        );
        // Without a stage the same frame has no red.
        let plain = world.render_offscreen_with_overlays_and_stage(
            &gpu.device,
            &gpu.queue,
            (vp, eye),
            size,
            &mut [],
            &[&overlay],
            None,
        );
        assert!(!red(plain.pixel(32, 24)));
    }
}
