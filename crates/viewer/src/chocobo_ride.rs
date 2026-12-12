//! The rented chocobo under the player (`world_core::chocobo`). The host
//! owns the ride; this draws the chocobo at the player's drawn position
//! and facing, running while the player moves and still otherwise.
//!
//! The model is the one the install keeps for riders (`FFXI_MOUNT`,
//! `asset_cache::creature::Creature::load_owned_mount`), whose still and
//! running clips carry the rider's clip names; its clip is kept in step
//! with the rider's ([`mount`]). Without that cache it is the stables'
//! own chocobo (NPC model 86 of the NPC model shelf, `FFXI_NPC_MODELS`)
//! with its idle and move clips on the host clock.
//!
//! The rider's own riding clips seat the body at a height of its own, and
//! the bodies differ: an Elvaan or a Galka rides well above a Hume, a
//! Tarutaru below. ENGINE-AUTHORED: the mount is sized to its rider, so
//! that the saddle meets the rider's hips ([`fit`]); how the original
//! sizes it is not known. A body without the riding clips is not drawn
//! while riding (the chocobo stands in for both, at its own size).
//! Without the shelf the chocobo is not drawn either; the ride still
//! works.
use asset_cache::creature::Motion;
use renderer::mesh::MeshRenderer;

/// The stables' chocobo: LandSandBoat's standard look 86 (Chocobo).
pub const LOOK: u16 = 86;

/// The mount drawn and its size: the rider's own mount when its cache is
/// there, else the stables' chocobo.
pub fn mount() -> Option<(std::sync::Arc<asset_cache::creature::Creature>, f32, bool)> {
    static MOUNT: std::sync::OnceLock<Option<std::sync::Arc<asset_cache::creature::Creature>>> =
        std::sync::OnceLock::new();
    let own = MOUNT.get_or_init(|| {
        let path = std::env::var_os("FFXI_MOUNT")?;
        match asset_cache::creature::Creature::read(std::path::Path::new(&path)) {
            Ok(mount) => Some(std::sync::Arc::new(mount)),
            Err(error) => {
                log::warn!("rider's mount unavailable ({error}); the stables' chocobo is drawn");
                None
            }
        }
    });
    match own {
        Some(mount) => Some((mount.clone(), 1., true)),
        None => crate::npc_body::npc_look(LOOK).map(|(rig, scale)| (rig, scale, false)),
    }
}

/// ENGINE-AUTHORED: where the rider's hips ride on the mount, as a part
/// of the mount's standing height.
const SEAT: f32 = 0.83;
/// ENGINE-AUTHORED: the sizes a mount is fitted within.
const FIT: std::ops::RangeInclusive<f32> = 0.6..=1.6;

/// The mount's size for a rider whose hips ride `hips` above the ground,
/// on a mount standing `height` tall at its own size.
pub fn fit(hips: f32, height: f32) -> f32 {
    if !(hips.is_finite() && height.is_finite()) || hips <= 0. || height <= 0. {
        return 1.;
    }
    (hips / (SEAT * height)).clamp(*FIT.start(), *FIT.end())
}

#[derive(Default)]
pub struct SceneChocobo {
    renderer: Option<MeshRenderer>,
    /// The pose uploaded last (motion, frame).
    pose: Option<(Motion, u32)>,
    /// The model's standing height at its own size.
    height: Option<f32>,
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
        // The rider's hips above the ground in its riding clip, when the
        // body is drawn on the mount.
        hips: Option<f32>,
        // How far through its riding clip the rider is (0..1), when the
        // body is drawn on the mount.
        phase: Option<f32>,
    ) -> Result<Option<&mut MeshRenderer>, String> {
        if state.ride.is_none() {
            return Ok(None);
        }
        let Some((rig, scale, own)) = mount() else {
            return Ok(None);
        };
        let motion = if state.moving {
            Motion::Move
        } else {
            Motion::Idle
        };
        let period = rig.period(motion).map_err(|e| e.to_string())?;
        // Owned clips run at 30 frames a second on the 60 Hz host clock.
        // The rider's own mount plays its clip in step with the rider's.
        let frame = match phase.filter(|p| own && p.is_finite()) {
            Some(phase) => (phase.rem_euclid(1.) * period)
                .floor()
                .min(period - 1.)
                .max(0.),
            None => ((state.clock.ticks() / 2) as f32 % period).floor(),
        };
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
        if self.height.is_none() {
            self.height = rig
                .mesh(Motion::Idle, 0.)
                .ok()
                .and_then(|m| m.bounds())
                .map(|b| b.size()[1] * scale);
        }
        let fitted = match (hips, self.height) {
            (Some(hips), Some(height)) => fit(hips, height),
            _ => 1.,
        };
        let renderer = self.renderer.as_mut().expect("uploaded chocobo");
        renderer.set_model(
            state.ride_model() * glam::Mat4::from_scale(glam::Vec3::splat(scale * fitted)),
        );
        Ok(Some(renderer))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mount_is_sized_to_its_riders_hips() {
        // A rider whose hips meet the saddle keeps the mount's own size.
        assert!((fit(SEAT * 2., 2.) - 1.).abs() < 1e-6);
        // A taller seat asks for a larger mount, a lower one a smaller.
        assert!(fit(2.2, 2.1) > 1.2 && fit(1.45, 2.1) < 0.9);
        // Within bounds, and unchanged on nonsense.
        assert_eq!(fit(100., 2.), 1.6);
        assert_eq!(fit(0.1, 2.), 0.6);
        assert_eq!(fit(f32::NAN, 2.), 1.);
        assert_eq!(fit(1., 0.), 1.);
    }
}
