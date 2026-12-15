//! Shared native particle renderer used by emotes and ordinary actions.
use asset_cache::original_emote_particle::{self as px, Blend, Draw, Facing, Visual, VisualKind};
use glam::{Mat4, Vec3};
use renderer::mesh::{MeshRenderer, SurfaceBlend};

/// Stage S3v: the camera-facing placement of a particle at engine `centre`
/// seen from `eye`, with its roll (about source z) and scale; `upright`
/// keeps the world vertical (turned about it only). Stage S3x:
/// `scale_after` scales along the facing axes after the roll (create flag
/// bit 1) instead of before it.
pub fn facing_matrix(
    centre: Vec3,
    eye: Vec3,
    roll: f32,
    scale: [f32; 3],
    upright: bool,
    scale_after: bool,
) -> Mat4 {
    let mut forward = centre - eye;
    if upright {
        forward.y = 0.;
    }
    let forward = forward.try_normalize().unwrap_or(Vec3::NEG_Z);
    let right = forward.cross(Vec3::Y).try_normalize().unwrap_or(Vec3::X);
    let up = right.cross(forward);
    let basis = Mat4::from_cols(
        right.extend(0.),
        (-up).extend(0.),
        forward.extend(0.),
        glam::Vec4::W,
    );
    let (r, s) = (
        Mat4::from_rotation_z(roll),
        Mat4::from_scale(Vec3::from(scale)),
    );
    if scale_after {
        Mat4::from_translation(centre) * basis * s * r
    } else {
        Mat4::from_translation(centre) * basis * r * s
    }
}

/// The native 2D projection of screen-overlay particles (SPEC-effects-4 §3).
pub fn screen_projection() -> renderer::mesh::ScreenProjection {
    renderer::mesh::ScreenProjection {
        fovy: px::screen::fovy(),
        near: px::screen::NEAR,
        far: px::screen::FAR,
    }
}

/// The engine placement of a particle drawn over the actor frame `actor`.
pub fn particle_matrix(draw: &Draw, actor: Mat4, eye: Vec3) -> Mat4 {
    let placed = actor * draw.matrix;
    let centre = placed.transform_point3(Vec3::ZERO);
    match draw.facing {
        Facing::Fixed => placed,
        Facing::Screen {
            roll,
            scale,
            scale_after,
        } => facing_matrix(centre, eye, roll, scale, false, scale_after),
        Facing::Upright {
            roll,
            scale,
            scale_after,
        } => facing_matrix(centre, eye, roll, scale, true, scale_after),
    }
}

/// The mesh of `visual` showing only `frame` (other frames collapsed to
/// zero-area triangles at their first vertex).
pub(crate) fn frame_mesh(visual: &Visual, frame: usize) -> engine::mesh::MeshData {
    let mut mesh = visual.layer().mesh.clone();
    if visual.frame_count() > 1 {
        let shown = visual.frame(frame);
        for (i, v) in mesh.vertices.iter_mut().enumerate() {
            if !shown.contains(&i) {
                v.position = [0.; 3];
            }
        }
    }
    mesh
}

/// Stage S3w: the mesh of a morph visual at the blend `weights`.
pub(crate) fn morph_mesh(visual: &Visual, weights: &[f32; 4]) -> engine::mesh::MeshData {
    let mut mesh = visual.layer().mesh.clone();
    for (v, p) in mesh.vertices.iter_mut().zip(visual.blend(weights)) {
        v.position = p;
    }
    mesh
}

/// The renderer's environment map stage for a particle's environment layer
/// (`px::Environment`): the map's turn, and for layer flag bit 1 the source
/// world (Y down) the turned vector is read in.
pub(crate) fn environment_map(env: &px::Environment) -> renderer::mesh::EnvironmentMap {
    renderer::mesh::EnvironmentMap {
        image: env.image,
        turn: env.turn_matrix(),
        world: env
            .view
            .then(|| glam::Mat3::from_diagonal(Vec3::new(1., -1., 1.))),
        colour: env.colour,
        clamp: env.clamp,
    }
}

/// The mesh a particle of `visual` shows.
pub(crate) fn particle_mesh(visual: &Visual, draw: &Draw) -> engine::mesh::MeshData {
    if visual.kind() == VisualKind::Morph {
        morph_mesh(visual, &draw.morph)
    } else {
        frame_mesh(visual, draw.frame)
    }
}

/// A separately owned action's particle renderers. Sharing the upload/render
/// machinery does not share emote clocks, schedules or action lifetimes.
#[derive(Default)]
pub struct ParticlePool {
    particles: Vec<ParticleRenderer>,
    /// re887: the light its additive world-space particles give while
    /// dynamic lighting is on (effects by default; a site's crystal is a
    /// local light).
    light: Option<renderer::lighting::LightKind>,
}
struct ParticleRenderer {
    visual: usize,
    blend: Blend,
    frame: usize,
    depth_write: bool,
    renderer: MeshRenderer,
}
impl ParticlePool {
    /// re887: a pool whose particles are `kind` lights (see
    /// `MeshRenderer::set_light_emitter`); the default pool's are effect
    /// lights.
    pub fn with_light(kind: renderer::lighting::LightKind) -> Self {
        Self {
            particles: Vec::new(),
            light: Some(kind),
        }
    }
    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        visuals: &[Visual],
        draws: &[Draw],
        eye: Vec3,
    ) -> Result<Vec<&mut MeshRenderer>, String> {
        self.update_inner(device, queue, format, visuals, draws, eye, false, false)
    }
    /// Screen-overlay draws (create bits 2+3, SPEC-effects-4): each draw's
    /// `overlay` placement in camera space under the native 2D projection
    /// and the target's aspect, fog off. Every draw must carry one. Keep
    /// these in a pool of their own: its renderers stay in screen mode.
    pub fn update_screen(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        visuals: &[Visual],
        draws: &[Draw],
    ) -> Result<Vec<&mut MeshRenderer>, String> {
        if draws.iter().any(|d| d.overlay.is_none()) {
            return Err("screen-overlay pool given a draw without a 2D placement".into());
        }
        self.update_inner(
            device,
            queue,
            format,
            visuals,
            draws,
            Vec3::ZERO,
            false,
            true,
        )
    }
    /// The owned Outer Horutoto hk fallback uses its ordinary material, not
    /// weather ownership or weather visibility factors. Caller binds this pool
    /// to a validated scene cache; other MMB resources stay unsupported here.
    #[allow(clippy::too_many_arguments)]
    pub fn update_scene(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        visuals: &[Visual],
        draws: &[Draw],
        eye: Vec3,
    ) -> Result<Vec<&mut MeshRenderer>, String> {
        self.update_inner(device, queue, format, visuals, draws, eye, true, false)
    }
    #[allow(clippy::too_many_arguments)]
    fn update_inner(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        visuals: &[Visual],
        draws: &[Draw],
        eye: Vec3,
        scene: bool,
        screen: bool,
    ) -> Result<Vec<&mut MeshRenderer>, String> {
        if draws.iter().any(|draw| {
            visuals.get(draw.visual).is_some_and(|v| {
                v.kind().is_mmb()
                    && !(scene
                        && v.name() == *b"hk  "
                        && v.kind() == VisualKind::MmbTextured
                        && draw.blend == Blend::Additive
                        && !draw.depth_write
                        && v.mmb_sections().len() == 1
                        && v.mmb_sections()[0].material == 0x8000)
            })
        }) {
            return Err(
                "typed MMB particle materials require the weather owner/ordered combiner path"
                    .into(),
            );
        }
        let mut used = vec![false; self.particles.len()];
        let mut chosen = Vec::new();
        for draw in draws {
            if draw.fire_distortion.is_some() && draw.fire_prepared_alpha.is_none() {
                log::debug!("Fire distortion skipped: prepared actor opacity is unavailable");
                continue;
            }
            let visual = visuals
                .get(draw.visual)
                .ok_or("Action particle missing cached visual")?;
            if let Some(scalar) = draw.fire_distortion {
                let layer = visual.layer();
                let opaque = layer.opacity.iter().filter(|v| **v == 1.).count();
                let transparent = layer.opacity.iter().filter(|v| **v == 0.).count();
                if scalar.to_bits() != 0x3dcc_cccd
                    || visual.name() != *b"hi17"
                    || visual.kind() != VisualKind::Mesh
                    || visual.frame_count() != 1
                    || layer.mesh.vertices.len() != 144
                    || layer.mesh.indices.len() != 144
                    || opaque != 72
                    || transparent != 72
                    || draw.depth_write
                    || draw.blend != Blend::Alpha
                {
                    return Err(
                        "Fire distortion source does not match admitted mesh fixture".into(),
                    );
                }
            }
            let found = (0..self.particles.len())
                .find(|i| {
                    !used[*i]
                        && self.particles[*i].depth_write == draw.depth_write
                        && self.particles[*i].visual == draw.visual
                        && self.particles[*i].blend == draw.blend
                        && self.particles[*i].frame == draw.frame
                })
                .or_else(|| {
                    (0..self.particles.len()).find(|i| {
                        !used[*i]
                            && self.particles[*i].depth_write == draw.depth_write
                            && self.particles[*i].visual == draw.visual
                            && self.particles[*i].blend == draw.blend
                    })
                });
            let index = match found {
                Some(i) => i,
                None => {
                    let layer = visual.layer();
                    let mesh = particle_mesh(visual, draw);
                    let mut renderer = MeshRenderer::new_with_cull(device, format, None);
                    renderer.upload_dynamic(device, queue, &mesh);
                    renderer
                        .attach_particle_surface(
                            device,
                            queue,
                            &mesh,
                            &layer.surface,
                            &layer.opacity,
                            draw.depth_write,
                        )
                        .map_err(|error| {
                            format!(
                                "particle {} ({:?}, repeat={}): {error}",
                                String::from_utf8_lossy(&visual.name()),
                                visual.kind(),
                                layer.surface.repeat
                            )
                        })?;
                    renderer.set_surface_blend(match draw.blend {
                        Blend::Additive => SurfaceBlend::Additive,
                        Blend::Subtractive => SurfaceBlend::Subtractive,
                        Blend::Alpha | Blend::Darken => SurfaceBlend::Alpha,
                    });
                    renderer.set_unlit(true);
                    renderer.set_fog_enabled(if visual.kind().is_mmb() {
                        true
                    } else {
                        draw.blend == Blend::Alpha && layer.fog
                    });
                    renderer.set_mmb_combiner(
                        visual
                            .kind()
                            .is_mmb()
                            .then_some(renderer::mesh::MmbCombiner::TexturedAlways),
                    );
                    if screen {
                        // SPEC-effects-4 §3, §4: own projection, no fog.
                        renderer.set_fog_enabled(false);
                        renderer.set_screen_projection(Some(screen_projection()))?;
                    } else {
                        // re887: world particles light their surroundings
                        // while dynamic lighting is on (additive only).
                        renderer.set_light_emitter(Some(
                            self.light
                                .unwrap_or(::renderer::lighting::LightKind::Effect),
                        ));
                    }
                    self.particles.push(ParticleRenderer {
                        visual: draw.visual,
                        blend: draw.blend,
                        frame: draw.frame,
                        depth_write: draw.depth_write,
                        renderer,
                    });
                    used.push(false);
                    self.particles.len() - 1
                }
            };
            used[index] = true;
            let p = &mut self.particles[index];
            p.renderer
                .set_fire_distortion(draw.fire_distortion.zip(draw.fire_prepared_alpha))?;
            p.renderer
                .set_environment(draw.environment.as_ref().map(environment_map));
            if visual.kind() == VisualKind::Morph {
                p.renderer
                    .update_dynamic(queue, &morph_mesh(visual, &draw.morph))?;
            } else if visual.frame_count() > 1 && p.frame != draw.frame {
                p.renderer
                    .update_dynamic(queue, &frame_mesh(visual, draw.frame))?;
                p.frame = draw.frame;
            }
            p.renderer.set_model(match draw.overlay {
                Some(raw) if screen => px::screen::view_matrix(raw),
                _ => particle_matrix(draw, Mat4::IDENTITY, eye),
            });
            p.renderer.set_surface_parameters(
                if draw.blend == Blend::Darken {
                    [0., 0., 0., draw.tint[3]]
                } else {
                    draw.tint
                },
                draw.uv,
            )?;
            chosen.push(index);
        }
        let mut slots: Vec<_> = self
            .particles
            .iter_mut()
            .map(|p| Some(&mut p.renderer))
            .collect();
        Ok(chosen.into_iter().filter_map(|i| slots[i].take()).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// The renderer's stage turns the normal as the particle layer says
    /// the client does, with and without the view pass (flag bit 1).
    #[test]
    fn environment_stage_matches_the_layer() {
        let view = Mat4::look_at_rh(Vec3::new(2., 3., 4.), Vec3::new(0., 1., 0.), Vec3::Y);
        let camera = renderer::mesh::camera_axes(Mat4::perspective_rh(1., 1.3, 0.1, 50.) * view);
        let source = glam::Mat3::from_diagonal(Vec3::new(1., -1., 1.));
        for view_pass in [false, true] {
            let env = px::Environment {
                image: 1,
                turn: [-0.3, -(0.7 + std::f32::consts::FRAC_PI_2), 1.1],
                view: view_pass,
                colour: [1., 0.5, 0.25],
                clamp: true,
            };
            let map = environment_map(&env);
            assert_eq!((map.image, map.colour, map.clamp), (1, env.colour, true));
            let normal = Vec3::new(0.2, -0.9, 0.3).normalize();
            let want = env.coordinates(normal, camera, source);
            let got = map.texture_matrix(camera) * normal;
            assert!((got.x - want[0]).abs() < 1e-5 && (got.y - want[1]).abs() < 1e-5);
        }
    }
    #[test]
    fn particle_pool_rejects_mmb_before_partial_upload_and_keeps_ordinary_particles() {
        use asset_cache::original_emote_particle::weather::{Camera, WeatherSimulation};
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let Some(gpu) = renderer::Headless::new() else {
            return;
        };
        let cache = asset_cache::weather::bake(std::path::Path::new(&root), &[109, 251]).unwrap();
        let c = Camera {
            view: Mat4::IDENTITY,
            distance: 1000.,
        };
        let clouds = &cache.effects[&251][b"rain"];
        let mut sim = WeatherSimulation::new(
            std::sync::Arc::new(clouds.particles.clone()),
            &clouds.direct,
            1,
        )
        .unwrap();
        sim.advance_to_at(1, c, None, 0.5).unwrap();
        let mmb = sim.draws(c, 1.).unwrap()[0];
        let rain = &cache.effects[&109][b"rain"];
        let mut sim =
            WeatherSimulation::new(std::sync::Arc::new(rain.particles.clone()), &rain.direct, 1)
                .unwrap();
        sim.advance_to_at(122, c, None, 0.5).unwrap();
        let mut ordinary = sim
            .draws(c, 1.)
            .unwrap()
            .into_iter()
            .find(|d| rain.particles.visuals()[d.visual].kind() == VisualKind::Sprite)
            .unwrap();
        let mut visuals = clouds.particles.visuals().to_vec();
        ordinary.visual += visuals.len();
        visuals.extend(rain.particles.visuals().iter().cloned());
        let mut pool = ParticlePool::default();
        let error = pool
            .update(
                &gpu.device,
                &gpu.queue,
                wgpu::TextureFormat::Rgba8UnormSrgb,
                &visuals,
                &[ordinary, mmb],
                Vec3::ZERO,
            )
            .err()
            .unwrap();
        assert!(error.contains("weather owner"));
        assert!(
            pool.particles.is_empty(),
            "frame validation must reject before uploading its preceding ordinary draw"
        );
        let renderers = pool
            .update(
                &gpu.device,
                &gpu.queue,
                wgpu::TextureFormat::Rgba8UnormSrgb,
                &visuals,
                &[ordinary],
                Vec3::ZERO,
            )
            .unwrap();
        assert_eq!(renderers.len(), 1);
        drop(renderers);
        assert_eq!(pool.particles.len(), 1);
    }
}
