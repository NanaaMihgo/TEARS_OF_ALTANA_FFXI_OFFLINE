//! Resident world-anchored water. Absolute saved host ticks drive repeat UV;
//! no wall-clock accumulator, source lifecycle or water collision is introduced.
use engine::water::{uv_offset, WaterBlend, WaterLayer};
use renderer::mesh::{MeshRenderer, SurfaceBlend};

pub struct Water {
    renderer: MeshRenderer,
    tint: [f32; 4],
    uv_per_tick: [f32; 2],
    /// An ordinary (alpha-blended) layer takes the optional water shading;
    /// the additive, subtractive and darkening layers over it do not.
    shaded: bool,
}

/// Whether the layer's owned model has no texture (its images are the
/// single texels the bake gives such a layer).
fn untextured(layer: &WaterLayer) -> bool {
    !layer.surface.images.is_empty()
        && layer
            .surface
            .images
            .iter()
            .all(|i| (i.width, i.height) == (1, 1))
}

/// The tint of an untextured layer. The layer's tint is held over 128, the
/// scale a texel is multiplied by; without a texel the client's colour is
/// twice vertex colour times tint, both over 255, in display values (the
/// mesh shader's `MmbCombiner::Untextured`), so the muddy water of the
/// Bastok Mines is a dark brown. The shader multiplies in linear light.
fn untextured_tint(tint: [f32; 4]) -> [f32; 4] {
    let linear = |c: f32| {
        let c = (0.5 * c).max(0.);
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    [linear(tint[0]), linear(tint[1]), linear(tint[2]), tint[3]]
}

impl Water {
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        layer: WaterLayer,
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
        renderer.set_surface_blend(match layer.blend {
            WaterBlend::Alpha => SurfaceBlend::Alpha,
            WaterBlend::Additive => SurfaceBlend::Additive,
            WaterBlend::Subtractive => SurfaceBlend::Subtractive,
            WaterBlend::Darken => SurfaceBlend::Darken,
        });
        // re742: each layer draws as one object, stacked by its mean height.
        let height = layer
            .mesh
            .vertices
            .iter()
            .map(|v| f64::from(v.position[1]))
            .sum::<f64>()
            / layer.mesh.vertices.len().max(1) as f64;
        renderer.set_layered(Some(height as f32));
        let tint = if untextured(&layer) {
            untextured_tint(layer.tint)
        } else {
            layer.tint
        };
        renderer.set_surface_parameters(tint, [0.; 2])?;
        let at = layer.mesh.vertices.first().map(|v| v.position);
        log::info!("cached authored water uploaded: {:?}; {:?}; first vertex {at:?}; world-anchored, scene lighting/fog, saved tick UV rate={:?}; source lifecycle/collision remain unassigned", renderer.upload_stats(), renderer.surface_stats(),layer.uv_per_tick);
        Ok(Self {
            renderer,
            tint,
            uv_per_tick: layer.uv_per_tick,
            shaded: layer.blend == WaterBlend::Alpha,
        })
    }

    pub fn update(&mut self, ticks: u64) -> &mut MeshRenderer {
        self.renderer
            .set_surface_parameters(self.tint, uv_offset(self.uv_per_tick, ticks))
            .expect("validated water parameters");
        // The optional water shading's clock: seconds, wrapped every hour
        // (f32 keeps sub-frame steps that far).
        if self.shaded {
            self.renderer
                .set_water_surface(Some((ticks % 216_000) as f32 / 60.));
        }
        &mut self.renderer
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine::{
        mesh::{MeshData, MeshVertex},
        surface::{AlphaMode, MeshSurface, RgbaImage, SurfaceVertex},
    };
    use glam::{Mat4, Vec3};

    fn square(size: f32, z: f32, color: [f32; 3]) -> MeshData {
        MeshData {
            vertices: [
                [-size, -size, z],
                [size, -size, z],
                [size, size, z],
                [-size, size, z],
            ]
            .map(|p| MeshVertex::new(p, [0., 0., 1.], color))
            .to_vec(),
            indices: vec![0, 1, 2, 0, 2, 3],
        }
    }

    #[test]
    fn owned_cached_water_scene_renders_animation_and_clock_restore() {
        let Some(path) = std::env::var_os("FFXI_WATER_PROOF_BUNDLE") else {
            return;
        };
        let gpu = renderer::Headless::new().expect("cached water scene requires GPU");
        eprintln!("owned cached water adapter: {:?}", gpu.adapter_info);
        let bundle =
            asset_cache::bundle::ExplorationBundle::read(std::path::Path::new(&path)).unwrap();
        assert!(!bundle.water.is_empty());
        let (mesh, surface) = bundle.visual.unwrap();
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let mut world = MeshRenderer::new(&gpu.device, format);
        world.upload_dynamic(&gpu.device, &gpu.queue, &mesh);
        world
            .attach_surface(&gpu.device, &gpu.queue, &mesh, &surface)
            .unwrap();
        let clock = world_core::clock::WorldClock::default();
        world
            .set_lighting(renderer::mesh::Lighting::day_night(
                clock.phase(),
                clock.daylight(),
            ))
            .unwrap();
        let mut sky = bundle
            .sky
            .map(|layer| crate::sky::Sky::new(&gpu.device, &gpu.queue, format, layer).unwrap());
        let mut waters = bundle
            .water
            .into_iter()
            .map(|layer| Water::new(&gpu.device, &gpu.queue, format, layer).unwrap())
            .collect::<Vec<_>>();
        let output = std::env::var_os("FFXI_WATER_PROOF_OUTPUT").map(std::path::PathBuf::from);
        if let Some(path) = &output {
            std::fs::create_dir(path).unwrap();
        }
        for (name, target, distance) in [
            ("large-pond", Vec3::new(276.8877, -25.828651, 168.7157), 80.),
            ("small-pond", Vec3::new(500., -25., 700.), 40.),
        ] {
            let eye = target + Vec3::new(0., distance * 0.6, distance);
            let vp = renderer::perspective(1., 1280. / 720., 0.05, 2000.)
                * Mat4::look_at_rh(eye, target, Vec3::Y);
            let mut baseline_actors = Vec::new();
            if let Some(sky) = &mut sky {
                baseline_actors.push(sky.update(eye, clock.phase()).unwrap());
            }
            let base = world.render_offscreen_with_actors(
                &gpu.device,
                &gpu.queue,
                (vp, eye),
                (1280, 720),
                &mut baseline_actors,
                None,
            );
            let mut first = None;
            for (suffix, ticks) in [
                ("initial", clock.ticks()),
                ("scrolled", clock.ticks() + 600),
                ("restored", clock.ticks()),
            ] {
                let mut actors = waters
                    .iter_mut()
                    .map(|water| water.update(ticks))
                    .collect::<Vec<_>>();
                if let Some(sky) = &mut sky {
                    actors.push(sky.update(eye, clock.phase()).unwrap());
                }
                let frame = world.render_offscreen_with_actors(
                    &gpu.device,
                    &gpu.queue,
                    (vp, eye),
                    (1280, 720),
                    &mut actors,
                    None,
                );
                let changed = base
                    .pixels
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .zip(frame.pixels.as_chunks::<4>().0.iter())
                    .filter(|(a, b)| a != b)
                    .count();
                eprintln!("cached {name}/{suffix}: tick={ticks} changed_from_base={changed}");
                assert!(
                    changed > 100,
                    "cached water must be visible at its owned placement"
                );
                if let Some(first) = &first {
                    if suffix == "restored" {
                        assert_eq!(
                            &frame.pixels, first,
                            "restored ticks reproduce the actual world exactly"
                        );
                    } else {
                        assert_ne!(
                            &frame.pixels, first,
                            "actual cached UV motion must change the pond"
                        );
                    }
                } else {
                    first = Some(frame.pixels.clone());
                }
                if let Some(path) = &output {
                    frame
                        .write_png(&path.join(format!("{name}-{suffix}.png")))
                        .unwrap();
                }
            }
            if let Some(path) = &output {
                base.write_png(&path.join(format!("{name}-base.png")))
                    .unwrap();
            }
        }
    }

    #[test]
    fn water_saved_uv_stays_world_anchored_with_depth_alpha_fog_and_resident_geometry() {
        let Some(gpu) = renderer::Headless::new() else {
            return;
        };
        eprintln!("cached water proof adapter: {:?}", gpu.adapter_info);
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let layer = WaterLayer {
            mesh: square(0.8, -2., [1.; 3]),
            surface: MeshSurface {
                repeat: true,
                vertices: vec![
                    SurfaceVertex {
                        uv: [0.25; 2],
                        layer: 0,
                        alpha_cutoff: 0.,
                        alpha_mode: AlphaMode::BLEND,
                        opacity: 1.,
                    };
                    4
                ],
                images: vec![RgbaImage {
                    width: 2,
                    height: 2,
                    pixels: vec![
                        255, 0, 0, 255, 0, 0, 255, 255, 255, 0, 0, 255, 0, 0, 255, 255,
                    ],
                }],
            },
            opacity: vec![1.; 4],
            tint: [1., 1., 1., 0.5],
            uv_per_tick: [0.125, 0.],
            blend: WaterBlend::Alpha,
        };
        let mut water = Water::new(&gpu.device, &gpu.queue, format, layer.clone()).unwrap();
        let mut terrain = square(3., -3., [0., 0., 1.]);
        let foreground = square(0.2, -1., [0., 1., 0.]);
        let start = terrain.vertices.len() as u32;
        terrain.vertices.extend(foreground.vertices);
        terrain
            .indices
            .extend(foreground.indices.iter().map(|i| i + start));
        let mut world = MeshRenderer::new_with_cull(&gpu.device, format, None);
        world.upload(&gpu.device, &gpu.queue, &terrain);
        world.set_unlit(true);
        let vp = renderer::orthographic(-1., 1., -1., 1., 0.05, 10.);
        let first = world.render_offscreen_with_actor(
            &gpu.device,
            &gpu.queue,
            vp,
            Vec3::ZERO,
            (64, 64),
            water.update(0),
        );
        assert_eq!(
            first.pixel(31, 32),
            [0, 255, 0, 255],
            "foreground occludes water"
        );
        let pixel = first.pixel(15, 32);
        assert!(
            pixel[0].abs_diff(188) <= 2 && pixel[1] == 0 && pixel[2].abs_diff(188) <= 2,
            "alpha water over opaque background: {pixel:?}"
        );
        let stats = water.renderer.upload_stats();
        let surface = water.renderer.surface_stats().unwrap();
        let moved_uv = world.render_offscreen_with_actor(
            &gpu.device,
            &gpu.queue,
            vp,
            Vec3::ZERO,
            (64, 64),
            water.update(4),
        );
        assert_eq!(moved_uv.pixel(15, 32), [0, 0, 255, 255]);
        assert_ne!(
            first.pixels, moved_uv.pixels,
            "saved ticks animate the texture"
        );
        let restored = world.render_offscreen_with_actor(
            &gpu.device,
            &gpu.queue,
            vp,
            Vec3::ZERO,
            (64, 64),
            water.update(0),
        );
        assert_eq!(
            first.pixels, restored.pixels,
            "pause or restored clock preserves exact phase"
        );
        let eye = Vec3::new(1., 0., 0.);
        let shifted = world.render_offscreen_with_actor(
            &gpu.device,
            &gpu.queue,
            vp * Mat4::from_translation(-eye),
            eye,
            (64, 64),
            water.update(0),
        );
        assert_eq!(
            shifted.pixel(15, 32),
            [0, 0, 255, 255],
            "water remains in world coordinates when camera moves"
        );
        assert_ne!(shifted.pixels, first.pixels);
        assert_eq!(
            water.renderer.upload_stats().vertex_bytes,
            stats.vertex_bytes
        );
        assert_eq!(water.renderer.upload_stats().index_bytes, stats.index_bytes);
        assert_eq!(
            water.renderer.surface_stats().unwrap().texel_bytes,
            surface.texel_bytes
        );
        water.renderer.set_culling(false);
        let uncull = world.render_offscreen_with_actor(
            &gpu.device,
            &gpu.queue,
            vp,
            Vec3::ZERO,
            (64, 64),
            water.update(0),
        );
        assert_eq!(uncull.pixels, first.pixels);
        world
            .set_lighting(renderer::mesh::Lighting {
                sky: [0., 1., 0.],
                fog: [0., 0.1],
                ..Default::default()
            })
            .unwrap();
        let fog = world.render_offscreen_with_actor(
            &gpu.device,
            &gpu.queue,
            vp,
            Vec3::ZERO,
            (64, 64),
            water.update(0),
        );
        assert_eq!(
            fog.pixel(15, 32),
            [0, 255, 0, 255],
            "water inherits world fog"
        );
        water.tint[3] = 0.;
        let base = world.render_offscreen(&gpu.device, &gpu.queue, vp, Vec3::ZERO, 64, 64);
        let zero = world.render_offscreen_with_actor(
            &gpu.device,
            &gpu.queue,
            vp,
            Vec3::ZERO,
            (64, 64),
            water.update(0),
        );
        assert_eq!(
            zero.pixels, base.pixels,
            "zero water alpha reveals base exactly"
        );
        let mut invalid = layer;
        invalid.uv_per_tick[0] = f32::NAN;
        assert!(Water::new(&gpu.device, &gpu.queue, format, invalid).is_err());
    }

    #[test]
    fn water_without_a_texture_is_dark_mud_and_not_orange() {
        // Half a tint of 128 / 128 in display values.
        let t = untextured_tint([1., 0.5, 0., 0.25]);
        assert!((t[0] - 0.214).abs() < 1e-3 && t[1] < 0.06);
        assert_eq!((t[2], t[3]), (0., 0.25));
    }
}
