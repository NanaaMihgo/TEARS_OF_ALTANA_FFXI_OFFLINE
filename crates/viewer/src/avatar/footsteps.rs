//! The footfalls of a walking body, for its footstep sounds
//! (`asset_cache::footsteps`, `FFXI_FOOTSTEPS`).
//!
//! The client sounds a step when one of the skeleton's two foot points
//! (`formats::skeleton::point::{RIGHT_FOOT, LEFT_FOOT}`) comes down through
//! the height of the actor's own feet while it moves; the engine watches the
//! same points (baked with the sounds) on the pose it draws.
use super::*;
use asset_cache::footsteps::Foot;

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
    /// (`None`: a pose without these bones).
    fn foot_heights(&self, feet: &[Foot; 2]) -> Option<[f32; 2]> {
        let (_, bones, scale) = self.action_effect_pose().ok()?;
        let [right, left] = feet.map(|f| f.height(&bones));
        Some([right? * scale, left? * scale])
    }
    /// The steps the drawn body took since the last call; `feet` are its
    /// foot points, `None` while nobody listens.
    pub fn footfalls(&mut self, moving: bool, feet: Option<[Foot; 2]>) -> u8 {
        let heights = feet
            .filter(|_| moving)
            .and_then(|feet| self.foot_heights(&feet));
        if moving {
            log::trace!("foot heights {heights:?} ({feet:?})");
        }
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
