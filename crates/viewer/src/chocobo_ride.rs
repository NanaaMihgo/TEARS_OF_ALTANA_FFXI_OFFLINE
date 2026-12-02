//! The rented chocobo under the player (`world_core::chocobo`). The host
//! owns the ride; this draws the stables' own chocobo (NPC model 86 of the
//! NPC model shelf, `FFXI_NPC_MODELS`) at the player's drawn position and
//! facing, running while the player moves and idling otherwise.
//!
//! ENGINE-AUTHORED simplification: the engine has no mounted pose for the
//! character, so while riding the rider's own body is not drawn (the chocobo
//! stands in for both). Without the shelf the chocobo is not drawn either;
//! the ride still works.
use asset_cache::creature::Motion;
use renderer::mesh::MeshRenderer;

/// The stables' chocobo: LandSandBoat's standard look 86 (Chocobo).
pub const LOOK: u16 = 86;

#[derive(Default)]
pub struct SceneChocobo {
    renderer: Option<MeshRenderer>,
    /// The pose uploaded last (motion, frame).
    pose: Option<(Motion, u32)>,
}

impl SceneChocobo {
    /// The chocobo's renderer for this frame, or `None` when the player is
    /// not riding (or the model is unavailable).
    pub fn update(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        state: &crate::play::PlayState,
    ) -> Result<Option<&mut MeshRenderer>, String> {
        if state.ride.is_none() {
            return Ok(None);
        }
        let Some((rig, scale)) = crate::npc_body::npc_look(LOOK) else {
            return Ok(None);
        };
        let motion = if state.moving {
            Motion::Move
        } else {
            Motion::Idle
        };
        let period = rig.period(motion).map_err(|e| e.to_string())?;
        // Owned clips run at 30 frames a second on the 60 Hz host clock.
        let frame = ((state.clock.ticks() / 2) as f32 % period).floor();
        let pose = (motion, frame as u32);
        if self.renderer.is_none() {
            let mesh = rig.mesh(motion, frame).map_err(|e| e.to_string())?;
            let mut renderer = MeshRenderer::new(device, format);
            renderer.upload_dynamic(device, queue, &mesh);
            renderer.attach_surface(
                device,
                queue,
                &mesh,
                &rig.surface().map_err(|e| e.to_string())?,
            )?;
            self.renderer = Some(renderer);
            self.pose = Some(pose);
        } else if self.pose != Some(pose) {
            let mesh = rig.mesh(motion, frame).map_err(|e| e.to_string())?;
            if let Some(r) = self.renderer.as_mut() {
                r.update_dynamic(queue, &mesh)?;
            }
            self.pose = Some(pose);
        }
        let renderer = self.renderer.as_mut().expect("uploaded chocobo");
        renderer.set_model(state.ride_model() * glam::Mat4::from_scale(glam::Vec3::splat(scale)));
        Ok(Some(renderer))
    }
}
