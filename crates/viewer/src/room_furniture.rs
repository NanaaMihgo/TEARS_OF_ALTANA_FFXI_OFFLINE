//! The furniture set up in the Mog House room, drawn by its own models
//! (`FFXI_FURNITURE`, `asset_cache::furniture`). A piece without a model
//! (none baked, or its picture is particles only) is a plain box of its
//! size, so it can still be seen and moved.
use asset_cache::furniture::{Furniture, Model};
use engine::mesh::MeshData;
use glam::{Mat4, Vec3};
use renderer::mesh::MeshRenderer;
use world_core::mog_room::{furnishing, Placed};

struct Piece {
    item: u16,
    at: [i16; 3],
    turn: u8,
    renderer: MeshRenderer,
}

#[derive(Default)]
pub struct RoomFurniture {
    cache: Option<Furniture>,
    pieces: Vec<Piece>,
}

impl RoomFurniture {
    pub fn from_environment() -> Self {
        let cache = std::env::var_os("FFXI_FURNITURE").and_then(|path| {
            match Furniture::open(std::path::Path::new(&path)) {
                Ok(cache) => {
                    log::info!("owned furniture: {} models", cache.len());
                    Some(cache)
                }
                Err(error) => {
                    log::warn!("furniture models unavailable ({error}); plain boxes");
                    None
                }
            }
        });
        Self {
            cache,
            pieces: Vec::new(),
        }
    }
    /// Make the drawn pieces those that stand in the room.
    pub fn sync(
        &mut self,
        gpu: (&wgpu::Device, &wgpu::Queue, wgpu::TextureFormat),
        placed: &[Placed],
    ) {
        let same = |p: &Piece, q: &Placed| p.item == q.item && p.at == q.at && p.turn == q.turn;
        if self.pieces.len() == placed.len()
            && self.pieces.iter().zip(placed).all(|(p, q)| same(p, q))
        {
            return;
        }
        let mut old = std::mem::take(&mut self.pieces);
        for q in placed {
            // The model is kept while its piece moves.
            let kept = old.iter().position(|p| p.item == q.item);
            let mut renderer = match kept {
                Some(i) => old.swap_remove(i).renderer,
                None => self.upload(gpu, q.item),
            };
            renderer
                .set_model(Mat4::from_translation(q.position()) * Mat4::from_rotation_y(q.yaw()));
            self.pieces.push(Piece {
                item: q.item,
                at: q.at,
                turn: q.turn,
                renderer,
            });
        }
    }
    fn upload(
        &self,
        (device, queue, format): (&wgpu::Device, &wgpu::Queue, wgpu::TextureFormat),
        item: u16,
    ) -> MeshRenderer {
        let owned = self
            .cache
            .as_ref()
            .and_then(|c| match c.model(item) {
                Ok(model) => model,
                Err(error) => {
                    log::warn!("furniture {item}: {error}");
                    None
                }
            })
            .and_then(|model| {
                textured(device, queue, format, &model)
                    .map_err(|error| log::warn!("furniture {item}: {error}"))
                    .ok()
            });
        owned.unwrap_or_else(|| {
            let mut renderer = MeshRenderer::new(device, format);
            renderer.upload(device, queue, &plain(item));
            renderer
        })
    }
    pub fn renderers(&mut self) -> impl Iterator<Item = &mut MeshRenderer> {
        self.pieces.iter_mut().map(|p| &mut p.renderer)
    }
}

fn textured(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    format: wgpu::TextureFormat,
    (mesh, surface): &Model,
) -> Result<MeshRenderer, String> {
    let mut renderer = MeshRenderer::new(device, format);
    renderer.upload_dynamic(device, queue, mesh);
    renderer.attach_surface(device, queue, mesh, surface)?;
    renderer.set_zone_alpha(true);
    Ok(renderer)
}

/// A box of the piece's size on the floor (ENGINE).
fn plain(item: u16) -> MeshData {
    let (size, height) = furnishing(item).map_or(((1, 1), 50), |f| (f.size, f.height));
    let half = Vec3::new(
        f32::from(size.0) * 0.25,
        f32::from(height.clamp(10, 200)) / 200.,
        f32::from(size.1) * 0.25,
    ) * 0.9;
    let mut mesh = MeshData::new();
    viewer::scene_primitives::add_box(&mut mesh, Vec3::Y * half.y, half, [0.55, 0.42, 0.3]);
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plain_piece_is_a_box_on_the_floor() {
        let mesh = plain(2);
        assert!(!mesh.is_empty());
        let low = mesh.vertices.iter().map(|v| v.position[1]);
        assert!(low.fold(f32::MAX, f32::min).abs() < 1e-5);
    }
}
