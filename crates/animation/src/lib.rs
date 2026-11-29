//! `animation`: skeletal/keyframe playback and blending. Phase 3 consumes
//! keyframe chunks parsed by the `formats` crate; Phase 0 declares the data
//! model so the renderer can already bind a (currently identity) skinning
//! transform to entities.

use engine::ecs::Transform;
use glam::{Quat, Vec3};

/// One joint's local-space pose.
#[derive(Debug, Clone, Copy)]
pub struct Joint {
    pub translation: Vec3,
    pub rotation: Quat,
    pub scale: Vec3,
}

impl Default for Joint {
    fn default() -> Self {
        Self {
            translation: Vec3::ZERO,
            rotation: Quat::IDENTITY,
            scale: Vec3::ONE,
        }
    }
}

impl Joint {
    pub fn to_transform(&self) -> Transform {
        Transform {
            position: self.translation,
            rotation: self.rotation,
            scale: self.scale.x, // uniform for Phase 0
        }
    }
}

/// Per-entity animation state the renderer/scheduler advances each frame.
#[derive(Debug, Default)]
pub struct AnimationInstance {
    pub joints: Vec<Joint>,
    pub time: f32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_joint_is_identity() {
        let j = Joint::default();
        let t = j.to_transform();
        assert_eq!(t.position, Vec3::ZERO);
        assert_eq!(t.rotation, Quat::IDENTITY);
        assert_eq!(t.scale, 1.0);
    }
}
