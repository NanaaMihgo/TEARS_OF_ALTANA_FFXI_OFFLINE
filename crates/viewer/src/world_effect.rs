//! Resident world effects with explicit optional facing policies. Immutable
//! mesh/images use model uniforms; no source script/lifecycle execution occurs.
//! Opt-in V14 animation (UV scroll, spin) is a pure function of absolute host
//! ticks, like water, so a cold Continue draws the same frame.
use engine::world_effect::{EffectAnimation, EffectBlend, WorldEffectLayer};
use renderer::mesh::{MeshRenderer, SurfaceBlend};

/// The renderer pipeline for a cached effect blend policy.
pub fn surface_blend(blend: EffectBlend) -> SurfaceBlend {
    match blend {
        EffectBlend::Alpha => SurfaceBlend::Alpha,
        EffectBlend::Additive => SurfaceBlend::Additive,
        EffectBlend::Subtractive => SurfaceBlend::Subtractive,
    }
}

pub struct WorldEffect {
    renderer: MeshRenderer,
    billboard: Option<engine::world_effect::Billboard>,
    tint: [f32; 4],
    animation: EffectAnimation,
}
impl WorldEffect {
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        layer: WorldEffectLayer,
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
        renderer.set_surface_blend(surface_blend(layer.blend));
        renderer.set_surface_parameters(layer.tint, [0.; 2])?;
        renderer.set_unlit(layer.unlit);
        renderer.set_fog_enabled(layer.fog);
        // re887: a zone's additive world effect (a fire, a glow) is a local
        // light while dynamic lighting is on.
        if layer.blend == EffectBlend::Additive {
            renderer.set_light_emitter(Some(::renderer::lighting::LightKind::Local));
        }
        log::info!("cached static world effect uploaded: {:?}; {:?}; explicit world placement, two-sided, unlit={}, fog={}; source selector/billboard/material/lifecycle remain unassigned", renderer.upload_stats(), renderer.surface_stats(), layer.unlit, layer.fog);
        log::info!(
            "cached world effect facing policy: {:?}; animation {:?}; source facing flags remain unassigned",
            layer.billboard,
            layer.animation
        );
        Ok(Self {
            renderer,
            billboard: layer.billboard,
            tint: layer.tint,
            animation: layer.animation,
        })
    }
    /// Pose for this frame. A static layer (no V14 animation) only sets its
    /// legacy model (identity or billboard); its surface uniforms stay as
    /// uploaded.
    pub fn update(&mut self, eye: glam::Vec3, ticks: u64) -> Result<&mut MeshRenderer, String> {
        let model = match self.billboard {
            Some(facing) => facing.model(eye)?,
            None => self.animation.model(ticks),
        };
        self.renderer.set_model(model);
        if self.animation.uv_per_tick != [0.; 2] {
            self.renderer
                .set_surface_parameters(self.tint, self.animation.uv_offset(ticks))?;
        }
        Ok(&mut self.renderer)
    }
    #[cfg(test)]
    pub fn renderer(&mut self) -> &mut MeshRenderer {
        &mut self.renderer
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::{Mat4, Vec3};

    #[test]
    fn owned_billboard_cache_keeps_fire_visible_from_sides_and_restores_camera() {
        let Some(path) = std::env::var_os("FFXI_BILLBOARD_PROOF_BUNDLE") else {
            return;
        };
        let gpu = renderer::Headless::new().expect("owned billboard proof requires GPU");
        if let Ok(name) = std::env::var("FFXI_PROBE_GPU_NAME") {
            assert!(gpu.adapter_info.name.contains(&name));
        }
        eprintln!("owned billboard adapter: {:?}", gpu.adapter_info);
        let mut bundle =
            asset_cache::bundle::ExplorationBundle::read(std::path::Path::new(&path)).unwrap();
        assert_eq!(bundle.world_effects.len(), 1);
        let layer = bundle.world_effects.pop().unwrap();
        let facing = layer.billboard.expect("billboard cache required");
        assert_eq!(facing.mode, engine::world_effect::BillboardMode::Vertical);
        let pivot = Vec3::from(facing.pivot);
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let mut fixed = WorldEffect::new(
            &gpu.device,
            &gpu.queue,
            format,
            engine::world_effect::WorldEffectLayer {
                billboard: None,
                ..layer.clone()
            },
        )
        .unwrap();
        let mut spherical = WorldEffect::new(
            &gpu.device,
            &gpu.queue,
            format,
            engine::world_effect::WorldEffectLayer {
                billboard: Some(engine::world_effect::Billboard {
                    mode: engine::world_effect::BillboardMode::Spherical,
                    ..facing
                }),
                ..layer.clone()
            },
        )
        .unwrap();
        let tint = layer.tint;
        let mut vertical = WorldEffect::new(&gpu.device, &gpu.queue, format, layer).unwrap();
        let resident = vertical.renderer.upload_stats();
        let textures = vertical.renderer.surface_stats().unwrap();
        let (mesh, surface) = bundle.visual.unwrap();
        let mut world = MeshRenderer::new_with_cull(&gpu.device, format, None);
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
        let mut sky =
            crate::sky::Sky::new(&gpu.device, &gpu.queue, format, bundle.sky.unwrap()).unwrap();
        let mut water = bundle
            .water
            .into_iter()
            .map(|l| crate::water::Water::new(&gpu.device, &gpu.queue, format, l).unwrap())
            .collect::<Vec<_>>();
        let output = std::env::var_os("FFXI_BILLBOARD_PROOF_OUTPUT").map(std::path::PathBuf::from);
        if let Some(path) = &output {
            std::fs::create_dir(path).unwrap();
        }
        let mut first = None;
        let difference = |a: &renderer::OffscreenFrame, b: &renderer::OffscreenFrame| {
            a.pixels
                .as_chunks::<4>()
                .0
                .iter()
                .zip(b.pixels.as_chunks::<4>().0)
                .filter(|(a, b)| a != b)
                .count()
        };
        for (view, direction) in [
            ("front", Vec3::NEG_Z),
            ("east", Vec3::X),
            ("back", Vec3::Z),
            ("west", Vec3::NEG_X),
            ("pole", Vec3::Y),
            ("restored", Vec3::NEG_Z),
        ] {
            let eye = pivot
                + direction * 2.5
                + if view == "pole" {
                    Vec3::ZERO
                } else {
                    Vec3::Y * 0.2
                };
            let up = if view == "pole" { Vec3::Z } else { Vec3::Y };
            let vp = renderer::perspective(50f32.to_radians(), 16. / 9., 0.05, 2500.)
                * Mat4::look_at_rh(eye, pivot, up);
            let mut render = |effect: Option<&mut WorldEffect>| {
                let mut actors = water
                    .iter_mut()
                    .map(|w| w.update(clock.ticks()))
                    .collect::<Vec<_>>();
                actors.push(sky.update(eye, clock.phase()).unwrap());
                if let Some(effect) = effect {
                    actors.push(effect.update(eye, 0).unwrap());
                }
                world.render_offscreen_with_actors(
                    &gpu.device,
                    &gpu.queue,
                    (vp, eye),
                    (1280, 720),
                    &mut actors,
                    None,
                )
            };
            let base = render(None);
            let fixed_frame = render(Some(&mut fixed));
            let vertical_frame = render(Some(&mut vertical));
            let spherical_frame = render(Some(&mut spherical));
            let fixed_pixels = difference(&base, &fixed_frame);
            let vertical_pixels = difference(&base, &vertical_frame);
            let spherical_pixels = difference(&base, &spherical_frame);
            if matches!(view, "east" | "west") {
                assert_eq!(fixed_pixels, 0, "fixed source plane is edge-on");
            }
            if view != "pole" {
                assert!(
                    vertical_pixels > 100,
                    "vertical facing must be visible from all horizontal sides"
                );
            } else {
                assert_eq!(
                    vertical_pixels, 0,
                    "vertical facing retains world up at a pole"
                );
            }
            assert!(
                spherical_pixels > 100,
                "spherical facing must stay visible at a camera pole"
            );
            if view == "front" {
                assert_eq!(
                    vertical_frame.pixels, fixed_frame.pixels,
                    "front view retains source geometry exactly"
                );
                first = Some(vertical_frame.pixels.clone());
            }
            if view == "restored" {
                assert_eq!(vertical_frame.pixels, *first.as_ref().unwrap());
            }
            vertical.renderer.set_culling(false);
            assert_eq!(render(Some(&mut vertical)).pixels, vertical_frame.pixels);
            vertical.renderer.set_culling(true);
            vertical
                .renderer
                .set_surface_parameters([tint[0], tint[1], tint[2], 0.], [0.; 2])
                .unwrap();
            assert_eq!(render(Some(&mut vertical)).pixels, base.pixels);
            vertical
                .renderer
                .set_surface_parameters(tint, [0.; 2])
                .unwrap();
            assert_eq!(render(Some(&mut vertical)).pixels, vertical_frame.pixels);
            eprintln!("billboard {view}: fixed={fixed_pixels} vertical={vertical_pixels} spherical={spherical_pixels}; culling/zero-alpha/restoration exact");
            if let Some(path) = &output {
                for (name, frame) in [
                    ("base", base),
                    ("fixed", fixed_frame),
                    ("vertical", vertical_frame),
                    ("spherical", spherical_frame),
                ] {
                    frame
                        .write_png(&path.join(format!("{view}-{name}.png")))
                        .unwrap();
                }
            }
        }
        let after = vertical.renderer.upload_stats();
        assert_eq!(
            (
                resident.uploaded_vertices,
                resident.vertex_bytes,
                resident.index_bytes
            ),
            (
                after.uploaded_vertices,
                after.vertex_bytes,
                after.index_bytes
            )
        );
        assert_eq!(
            textures.texel_bytes,
            vertical.renderer.surface_stats().unwrap().texel_bytes
        );
        eprintln!("PASS owned billboard; resident={resident:?}, textures={textures:?}; immutable geometry/images; selected pivot={pivot:?}; source flags/lifecycle unassigned");
    }

    #[test]
    fn owned_cached_primitive_composes_with_sky_water_and_restores_without_uploads() {
        let Some(path) = std::env::var_os("FFXI_WORLD_EFFECT_PROOF_BUNDLE") else {
            return;
        };
        let gpu = renderer::Headless::new().expect("owned world effect proof requires GPU");
        if let Ok(name) = std::env::var("FFXI_PROBE_GPU_NAME") {
            assert!(gpu.adapter_info.name.contains(&name));
        }
        eprintln!("cached primitive adapter: {:?}", gpu.adapter_info);
        let bundle =
            asset_cache::bundle::ExplorationBundle::read(std::path::Path::new(&path)).unwrap();
        assert_eq!(
            bundle.world_effects.len(),
            1,
            "explicit single-primitive proof fixture"
        );
        assert!(bundle.sky.is_some() && !bundle.water.is_empty());
        let layer = bundle.world_effects.into_iter().next().unwrap();
        let tint = layer.tint;
        let bounds = layer.mesh.bounds().unwrap();
        let center = (Vec3::from(bounds.min) + Vec3::from(bounds.max)) * 0.5;
        let normal = Vec3::from(layer.mesh.vertices[0].normal);
        let extent = (Vec3::from(bounds.max) - Vec3::from(bounds.min))
            .max_element()
            .max(1.);
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let mut effect = WorldEffect::new(&gpu.device, &gpu.queue, format, layer).unwrap();
        let resident = effect.renderer.upload_stats();
        let textures = effect.renderer.surface_stats().unwrap();
        let (mesh, surface) = bundle.visual.unwrap();
        let mut world = MeshRenderer::new_with_cull(&gpu.device, format, None);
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
        let mut sky =
            crate::sky::Sky::new(&gpu.device, &gpu.queue, format, bundle.sky.unwrap()).unwrap();
        let mut water = bundle
            .water
            .into_iter()
            .map(|l| crate::water::Water::new(&gpu.device, &gpu.queue, format, l).unwrap())
            .collect::<Vec<_>>();
        let output =
            std::env::var_os("FFXI_WORLD_EFFECT_PROOF_OUTPUT").map(std::path::PathBuf::from);
        if let Some(path) = &output {
            std::fs::create_dir(path).unwrap();
        }
        for (view, sign) in [("front", 1.), ("back", -1.)] {
            let eye = center + normal * (sign * extent * 2.5) + Vec3::Y * extent * 0.2;
            let vp = renderer::perspective(50f32.to_radians(), 16. / 9., 0.05, 2500.)
                * Mat4::look_at_rh(eye, center, Vec3::Y);
            let mut render = |effect: Option<&mut MeshRenderer>| {
                let mut actors = water
                    .iter_mut()
                    .map(|w| w.update(clock.ticks()))
                    .collect::<Vec<_>>();
                actors.push(sky.update(eye, clock.phase()).unwrap());
                if let Some(effect) = effect {
                    actors.push(effect);
                }
                world.render_offscreen_with_actors(
                    &gpu.device,
                    &gpu.queue,
                    (vp, eye),
                    (1280, 720),
                    &mut actors,
                    None,
                )
            };
            let base = render(None);
            let frame = render(Some(effect.renderer()));
            let changed = base
                .pixels
                .as_chunks::<4>()
                .0
                .iter()
                .zip(frame.pixels.as_chunks::<4>().0)
                .filter(|(a, b)| a != b)
                .count();
            assert!(changed > 100, "cached world primitive must be visible");
            effect.renderer.set_culling(false);
            assert_eq!(render(Some(effect.renderer())).pixels, frame.pixels);
            effect.renderer.set_culling(true);
            effect
                .renderer
                .set_surface_parameters([tint[0], tint[1], tint[2], 0.], [0.; 2])
                .unwrap();
            assert_eq!(render(Some(effect.renderer())).pixels, base.pixels);
            effect
                .renderer
                .set_surface_parameters(tint, [0.; 2])
                .unwrap();
            let restored = render(Some(effect.renderer()));
            assert_eq!(
                restored.pixels, frame.pixels,
                "paused/restored static presentation is exact"
            );
            eprintln!("cached primitive {view}: tick={} changed_from_base={changed}; culling/zero-opacity/restoration exact",clock.ticks());
            if let Some(path) = &output {
                base.write_png(&path.join(format!("{view}-base.png")))
                    .unwrap();
                frame
                    .write_png(&path.join(format!("{view}-effect.png")))
                    .unwrap();
                restored
                    .write_png(&path.join(format!("{view}-restored.png")))
                    .unwrap();
            }
        }
        let after = effect.renderer.upload_stats();
        assert_eq!(
            (
                resident.uploaded_vertices,
                resident.vertex_bytes,
                resident.index_bytes
            ),
            (
                after.uploaded_vertices,
                after.vertex_bytes,
                after.index_bytes
            )
        );
        assert_eq!(
            textures.texel_bytes,
            effect.renderer.surface_stats().unwrap().texel_bytes
        );
        eprintln!("PASS cached primitive; resident={resident:?}, textures={textures:?}; runtime requires no DAT; source lifecycle remains unassigned");
    }
}
