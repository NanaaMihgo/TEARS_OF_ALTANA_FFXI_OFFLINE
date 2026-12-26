//! The footfalls of a walking body, for its footstep sounds
//! (`asset_cache::footsteps`, `FFXI_FOOTSTEPS`).
//!
//! The client sounds a step when one of the skeleton's two foot points
//! (`formats::skeleton::point::{RIGHT_FOOT, LEFT_FOOT}`) comes down through
//! the height of the actor's own feet while it moves; the engine watches the
//! same points on the pose it draws.
use super::*;

/// The heights of the two foot points above the body's own feet, last frame.
#[derive(Clone, Copy, Default)]
pub(super) struct Footfalls {
    heights: Option<[f32; 2]>,
}

impl Footfalls {
    /// The steps taken since the last call: a foot that was above the ground
    /// and no longer is. A standing body only forgets its heights.
    fn observe(&mut self, moving: bool, heights: Option<[f32; 2]>) -> u8 {
        let before = std::mem::replace(&mut self.heights, heights.filter(|_| moving));
        match (before, self.heights) {
            (Some(a), Some(b)) => a
                .iter()
                .zip(b)
                .filter(|(was, now)| **was > 0. && *now <= 0.)
                .count() as u8,
            _ => 0,
        }
    }
}

impl Playback {
    /// The two foot points' heights over the body's feet in the drawn pose
    /// (`None`: a body without its point table).
    pub fn foot_heights(&self) -> Option<[f32; 2]> {
        use formats::skeleton::point;
        let (_, points) = self.action_semantics()?;
        let (_, bones, scale) = self.action_effect_pose().ok()?;
        let height = |index: usize| {
            let p = points.iter().find(|p| usize::from(p.index()) == index)?;
            let at = p.position(*bones.get(usize::from(p.bone()))?);
            // The source's Y points down.
            Some(-at.y * scale)
        };
        Some([height(point::RIGHT_FOOT)?, height(point::LEFT_FOOT)?])
    }
    /// The steps the drawn body took since the last call.
    pub fn footfalls(&mut self, moving: bool) -> u8 {
        let heights = moving.then(|| self.foot_heights()).flatten();
        self.footfalls.observe(moving, heights)
    }
    /// The feet model the body wears (0: its own).
    pub fn feet_model(&self) -> u16 {
        self.feet_model
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_foot_sounds_once_as_it_comes_down() {
        let mut f = Footfalls::default();
        assert_eq!(f.observe(true, Some([0.1, -0.01])), 0);
        assert_eq!(f.observe(true, Some([0.02, 0.05])), 0);
        assert_eq!(f.observe(true, Some([-0.01, 0.1])), 1);
        assert_eq!(f.observe(true, Some([-0.02, 0.05])), 0);
        // Stopping forgets the raised foot.
        assert_eq!(f.observe(false, Some([0., -0.1])), 0);
        assert_eq!(f.observe(true, Some([-0.1, -0.1])), 0);
    }
}
