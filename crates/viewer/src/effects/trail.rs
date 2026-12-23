//! The weapon trails of the owned action routines (scheduler op 0x2C,
//! `asset_cache::action_effects::trail`): simulated on the swinging body's
//! drawn pose and drawn as one additive strip without a texture.
use asset_cache::action_effects::{holds::ActorHandle, scheduler::TrailRequest, trail, Entry};
use engine::{
    glam::{Mat4, Vec3},
    mesh::{MeshData, MeshVertex},
    surface::{AlphaMode, MeshSurface, RgbaImage, SurfaceVertex},
};
use renderer::mesh::{MeshRenderer, SurfaceBlend};

/// The corners of the longest strip: 79 lengths, two halves, two triangles.
const CORNERS: usize = 79 * 2 * 6;

/// One trail of a running action.
pub(super) struct Trail {
    at: u16,
    pub(super) actor: u32,
    pub(super) life: Option<ActorHandle>,
    /// The trail's place in the entry's list.
    index: usize,
    run: trail::Run,
    renderer: Option<MeshRenderer>,
}
impl Trail {
    /// The trails of an evaluation; one whose record the cache does not hold
    /// is left out.
    pub(super) fn all(entry: &Entry, requests: &[TrailRequest]) -> Vec<Self> {
        requests
            .iter()
            .filter_map(|r| {
                let found = entry.trail(r.tag)?;
                Some(Self {
                    at: r.at,
                    actor: r.actor,
                    life: r.life,
                    index: entry.trails.iter().position(|t| t.name == found.name)?,
                    run: trail::Run::new(found, r.duration, &r.args)?,
                    renderer: None,
                })
            })
            .collect()
    }
    pub(super) fn finished(&self) -> bool {
        self.run.finished()
    }
    /// Service the trail up to the action's `age`, the body at `body` (its
    /// source frame to the world's).
    pub(super) fn advance(&mut self, entry: &Entry, age: u64, body: Mat4) {
        let Some(since) = age.checked_sub(u64::from(self.at)) else {
            return;
        };
        self.run.advance(
            &entry.trails[self.index],
            u16::try_from(since).unwrap_or(u16::MAX),
            |p| body.transform_point3(p),
        );
    }
    pub(super) fn draw(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
    ) -> Result<Option<&mut MeshRenderer>, String> {
        let corners = self.run.triangles();
        let Some(last) = corners.last().copied() else {
            return Ok(None);
        };
        let mut vertices = Vec::with_capacity(CORNERS);
        let mut attributes = Vec::with_capacity(CORNERS);
        let mut opacity = Vec::with_capacity(CORNERS);
        // The unused corners close on the last one, so nothing of them shows.
        for n in 0..CORNERS {
            let (point, colour, alpha) = corners.get(n).copied().unwrap_or(last);
            vertices.push(MeshVertex::new(
                point.to_array(),
                Vec3::Y.to_array(),
                colour,
            ));
            attributes.push(SurfaceVertex {
                uv: [0.5; 2],
                layer: 0,
                alpha_cutoff: 0.,
                alpha_mode: AlphaMode::BLEND,
                opacity: 1.,
            });
            opacity.push(alpha);
        }
        let mesh = MeshData {
            vertices,
            indices: (0..CORNERS as u32).collect(),
        };
        if let Some(renderer) = &mut self.renderer {
            renderer.update_dynamic(queue, &mesh)?;
            renderer.update_surface_attributes(queue, &attributes, &opacity)?;
        } else {
            let mut renderer = MeshRenderer::new_with_cull(device, format, None);
            renderer.upload_dynamic(device, queue, &mesh);
            let surface = MeshSurface {
                repeat: false,
                vertices: attributes,
                images: vec![RgbaImage {
                    width: 1,
                    height: 1,
                    pixels: vec![255; 4],
                }],
            };
            renderer.attach_particle_surface(device, queue, &mesh, &surface, &opacity, false)?;
            renderer.set_surface_blend(SurfaceBlend::Additive);
            renderer.set_unlit(true);
            renderer.set_fog_enabled(false);
            self.renderer = Some(renderer);
        }
        Ok(self.renderer.as_mut())
    }
}
