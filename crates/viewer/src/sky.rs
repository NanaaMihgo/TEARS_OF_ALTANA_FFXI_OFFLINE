//! Cached, always-active authored sky presentation. No DAT reads or source
//! weather dispatch occur here. Geometry/images/opacity bind once per world;
//! ordinary frames update camera-follow translation and normalized clock tint.
use engine::sky::{SkyBlend, SkyColor, SkyLayer};
use glam::{Mat4, Vec3};
use renderer::mesh::{MeshRenderer, SurfaceBlend};

pub struct Sky {
    renderer: MeshRenderer,
    color: SkyColor,
}

impl Sky {
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        layer: SkyLayer,
    ) -> Result<Self, String> {
        layer.validate()?;
        let mut renderer = MeshRenderer::new_with_cull(device, format, None);
        renderer.upload_dynamic(device, queue, &layer.mesh);
        renderer.attach_surface_with_opacity(
            device,
            queue,
            &layer.mesh,
            &layer.surface,
            &layer.opacity,
        )?;
        renderer.set_unlit(true);
        renderer.set_fog_enabled(false);
        renderer.set_surface_blend(match layer.blend {
            SkyBlend::Alpha => SurfaceBlend::Alpha,
            SkyBlend::Additive => SurfaceBlend::Additive,
        });
        log::info!("cached authored sky uploaded: {:?}; {:?}; camera-XYZ, unlit, independent fog; source weather activation remains unassigned",renderer.upload_stats(),renderer.surface_stats());
        Ok(Self {
            renderer,
            color: layer.color,
        })
    }

    pub fn update(&mut self, eye: Vec3, coordinate: f32) -> Result<&mut MeshRenderer, String> {
        if !eye.is_finite() {
            return Err("invalid sky camera".into());
        }
        let tint = self.color.tint(coordinate)?;
        self.renderer.set_surface_parameters(tint, [0.; 2])?;
        self.renderer.set_model(Mat4::from_translation(eye));
        Ok(&mut self.renderer)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine::{
        mesh::{MeshData, MeshVertex},
        sky::CurveMode,
        surface::{AlphaMode, MeshSurface, RgbaImage, SurfaceVertex},
    };

    #[test]
    fn cached_sky_tracks_and_camera_follow_ignore_scene_fog_and_preserve_depth() {
        let Some(gpu) = renderer::Headless::new() else {
            return;
        };
        eprintln!("cached sky proof adapter: {:?}", gpu.adapter_info);
        // A large red plane behind the terrain, viewed from within a sky-like
        // camera-relative shell. A foreground blue square verifies occlusion.
        let mesh = MeshData {
            vertices: [
                [-10., -10., -5.],
                [10., -10., -5.],
                [10., 10., -5.],
                [-10., 10., -5.],
            ]
            .map(|p| MeshVertex::new(p, [0., 0., 1.], [1.; 3]))
            .to_vec(),
            indices: vec![0, 1, 2, 0, 2, 3],
        };
        let layer = SkyLayer {
            surface: MeshSurface {
                repeat: true,
                vertices: vec![
                    SurfaceVertex {
                        uv: [0.5; 2],
                        layer: 0,
                        alpha_cutoff: 0.,
                        alpha_mode: AlphaMode::BLEND,
                        opacity: 1.,
                    };
                    4
                ],
                images: vec![RgbaImage {
                    width: 1,
                    height: 1,
                    pixels: vec![255, 0, 0, 255],
                }],
            },
            mesh,
            opacity: vec![1.; 4],
            color: SkyColor {
                constant: [1.; 4],
                tracks: std::array::from_fn(|_| vec![[0., 0.1], [0.5, 0.5], [1., 0.1]]),
                mode: CurveMode::Replace,
            },
            blend: SkyBlend::Alpha,
        };
        let mut sky = Sky::new(
            &gpu.device,
            &gpu.queue,
            wgpu::TextureFormat::Rgba8UnormSrgb,
            layer,
        )
        .unwrap();
        let mut terrain = MeshData::new();
        terrain.push_triangle(
            [-0.3, -0.3, -1.],
            [0.3, -0.3, -1.],
            [0.3, 0.3, -1.],
            [0., 0., 1.],
            [0., 0., 1.],
        );
        terrain.push_triangle(
            [-0.3, -0.3, -1.],
            [0.3, 0.3, -1.],
            [-0.3, 0.3, -1.],
            [0., 0., 1.],
            [0., 0., 1.],
        );
        let mut world =
            MeshRenderer::new_with_cull(&gpu.device, wgpu::TextureFormat::Rgba8UnormSrgb, None);
        world.upload(&gpu.device, &gpu.queue, &terrain);
        world.set_unlit(true);
        world
            .set_lighting(renderer::mesh::Lighting {
                sky: [0., 1., 0.],
                fog: [0., 0.1],
                strength: 0.,
                ..Default::default()
            })
            .unwrap();
        let projection = renderer::perspective(1., 1., 0.05, 100.);
        let mut first = None;
        for eye in [Vec3::ZERO, Vec3::new(100., 30., -400.)] {
            let vp = projection * Mat4::look_to_rh(eye, Vec3::NEG_Z, Vec3::Y);
            // Shift the terrain with the camera only for this controlled view.
            world.set_model(Mat4::from_translation(eye));
            let actor = sky.update(eye, 0.5).unwrap();
            let stats = actor.upload_stats();
            let frame = world.render_offscreen_with_actor(
                &gpu.device,
                &gpu.queue,
                vp,
                eye,
                (64, 64),
                actor,
            );
            assert_eq!(
                frame.pixel(32, 32),
                [0, 255, 0, 255],
                "fogged foreground remains in front of sky"
            );
            let pixel = frame.pixel(2, 2);
            assert!(
                pixel[0].abs_diff(188) <= 1 && pixel[1] == 0 && pixel[2] == 0,
                "unlit unfogged linear red0.5: {pixel:?}"
            );
            if let Some(first) = &first {
                assert_eq!(&frame.pixels, first, "sky follows full camera translation");
            } else {
                first = Some(frame.pixels.clone());
            }
            let actor = sky.update(eye, 0.).unwrap();
            let dark = world.render_offscreen_with_actor(
                &gpu.device,
                &gpu.queue,
                vp,
                eye,
                (64, 64),
                actor,
            );
            assert!(dark.pixel(2, 2)[0].abs_diff(89) <= 1);
            assert_eq!(dark.pixel(32, 32), frame.pixel(32, 32));
            assert_eq!(actor.upload_stats().vertex_bytes, stats.vertex_bytes);
            assert_eq!(actor.upload_stats().index_bytes, stats.index_bytes);
            assert_eq!(actor.upload_stats().uploaded_vertices, 4);
        }
        assert!(sky.update(Vec3::ZERO, f32::NAN).is_err());
        assert!(sky.update(Vec3::splat(f32::NAN), 0.5).is_err());
        let actor = sky.update(Vec3::ZERO, 0.5).unwrap();
        actor.set_culling(false);
        world.set_model(Mat4::IDENTITY);
        let frame = world.render_offscreen_with_actor(
            &gpu.device,
            &gpu.queue,
            projection,
            Vec3::ZERO,
            (64, 64),
            actor,
        );
        assert_eq!(frame.pixels, first.unwrap());
    }
}
