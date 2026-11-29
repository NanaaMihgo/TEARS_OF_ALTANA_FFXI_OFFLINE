//! Field target selection order (re719).
//!
//! Which candidate Tab (and the `<st>` sub-target cursor) picks first and
//! where each further press goes. The candidates themselves are chosen by the
//! callers: within the original 50-unit targeting range, in line of sight,
//! visible and selectable. This module only orders them, so the same rules
//! serve Tab and the sub-target cursor.
//!
//! Two modes, chosen on the Settings Controls page (`auto_target`):
//!
//! - [`AutoTarget::AnyDirection`] (the default, the player's request): every
//!   candidate around the player counts, 360 degrees, including behind the
//!   player and the camera. The first press takes the nearest; further presses
//!   step outward by distance, with the angle from the player's facing as the
//!   tiebreak, and wrap.
//! - [`AutoTarget::InView`] (the original client's rule, see
//!   docs/RE_COMPLETION_PROGRAM.md, re719): the first press takes the nearest candidate in the
//!   front half-space of the player's facing, else the nearest in front of the
//!   camera; further presses step left to right across the view, and only
//!   candidates in front of the camera take part.
use glam::Vec2;
pub use viewer::settings::AutoTarget;

/// One candidate: its id and its ground-plane offset from the player.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Candidate {
    pub id: u32,
    pub offset: Vec2,
}

/// The player's facing and the camera's yaw, as `PlayState` keeps them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    /// Player heading: facing is `(sin h, cos h)` in x/z.
    pub heading: f32,
    /// Camera yaw: the view looks along `(-sin y, -cos y)` in x/z.
    pub yaw: f32,
}
impl Frame {
    fn facing(self) -> Vec2 {
        Vec2::new(self.heading.sin(), self.heading.cos())
    }
    fn view(self) -> (Vec2, Vec2) {
        let (sin, cos) = self.yaw.sin_cos();
        (Vec2::new(-sin, -cos), Vec2::new(cos, -sin))
    }
    /// Signed angle of `offset` left (negative) to right (positive) of the view.
    pub fn bearing(self, offset: Vec2) -> f32 {
        if offset == Vec2::ZERO {
            return 0.;
        }
        let (forward, right) = self.view();
        offset.dot(right).atan2(offset.dot(forward))
    }
    /// Unsigned angle of `offset` away from the player's facing.
    fn off_facing(self, offset: Vec2) -> f32 {
        if offset == Vec2::ZERO {
            return 0.;
        }
        let f = self.facing();
        offset.perp_dot(f).atan2(offset.dot(f)).abs()
    }
    /// In front of the camera (the half-space the view looks into).
    pub fn in_view(self, offset: Vec2) -> bool {
        offset == Vec2::ZERO || offset.dot(self.view().0) > 0.
    }
    fn in_front(self, offset: Vec2) -> bool {
        offset.dot(self.facing()) >= 0.
    }
}

/// The cycle order of `candidates` under `mode`. In view-only mode the
/// candidates behind the camera are dropped.
pub fn order(mode: AutoTarget, frame: Frame, candidates: &[Candidate]) -> Vec<Candidate> {
    let mut list: Vec<Candidate> = match mode {
        AutoTarget::AnyDirection => candidates.to_vec(),
        AutoTarget::InView => candidates
            .iter()
            .copied()
            .filter(|c| frame.in_view(c.offset))
            .collect(),
    };
    match mode {
        AutoTarget::AnyDirection => list.sort_by(|a, b| {
            a.offset
                .length_squared()
                .total_cmp(&b.offset.length_squared())
                .then(
                    frame
                        .off_facing(a.offset)
                        .total_cmp(&frame.off_facing(b.offset)),
                )
                .then(a.id.cmp(&b.id))
        }),
        AutoTarget::InView => list.sort_by(|a, b| {
            frame
                .bearing(a.offset)
                .total_cmp(&frame.bearing(b.offset))
                .then(a.id.cmp(&b.id))
        }),
    }
    list
}

/// The first pick with nothing selected. `preferred` (the engaged opponent,
/// or for the sub-target cursor the current target) wins when it is a
/// candidate the mode allows.
pub fn first(
    mode: AutoTarget,
    frame: Frame,
    candidates: &[Candidate],
    preferred: Option<u32>,
) -> Option<u32> {
    let allowed = order(mode, frame, candidates);
    if let Some(id) = preferred.filter(|id| allowed.iter().any(|c| c.id == *id)) {
        return Some(id);
    }
    let nearest = |list: &mut dyn Iterator<Item = &Candidate>| {
        list.min_by(|a, b| {
            a.offset
                .length_squared()
                .total_cmp(&b.offset.length_squared())
                .then(a.id.cmp(&b.id))
        })
        .map(|c| c.id)
    };
    match mode {
        AutoTarget::AnyDirection => allowed.first().map(|c| c.id),
        // The original's nearest in front of the player's facing (any
        // camera), else the nearest the camera sees.
        AutoTarget::InView => nearest(&mut candidates.iter().filter(|c| frame.in_front(c.offset)))
            .or_else(|| nearest(&mut allowed.iter())),
    }
}

/// The pick after `current` (or before it, `reverse`); with no current
/// selection in the order, the [`first`] pick.
pub fn next(
    mode: AutoTarget,
    frame: Frame,
    candidates: &[Candidate],
    current: Option<u32>,
    preferred: Option<u32>,
    reverse: bool,
) -> Option<u32> {
    let list = order(mode, frame, candidates);
    match list.iter().position(|c| Some(c.id) == current) {
        Some(index) => {
            let n = list.len();
            Some(
                list[if reverse {
                    (index + n - 1) % n
                } else {
                    (index + 1) % n
                }]
                .id,
            )
        }
        None => first(mode, frame, candidates, preferred),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::{FRAC_PI_2, PI};

    /// Player faces +z (heading 0); the camera sits behind and looks along +z
    /// (yaw pi).
    const FRAME: Frame = Frame {
        heading: 0.,
        yaw: PI,
    };
    fn c(id: u32, x: f32, z: f32) -> Candidate {
        Candidate {
            id,
            offset: Vec2::new(x, z),
        }
    }

    #[test]
    fn any_direction_picks_the_nearest_even_behind_player_and_camera() {
        let list = [c(1, 0., 10.), c(2, 0., -3.), c(3, 8., 0.)];
        assert_eq!(first(AutoTarget::AnyDirection, FRAME, &list, None), Some(2));
        // The original rule keeps to the front.
        assert_eq!(first(AutoTarget::InView, FRAME, &list, None), Some(3));
    }

    #[test]
    fn any_direction_cycles_outward_by_distance_and_wraps_both_ways() {
        let list = [c(1, 0., 10.), c(2, 0., -3.), c(3, 8., 0.), c(4, -20., -20.)];
        let mode = AutoTarget::AnyDirection;
        let mut seen = vec![];
        let mut at = None;
        for _ in 0..list.len() {
            at = next(mode, FRAME, &list, at, None, false);
            seen.push(at.unwrap());
        }
        assert_eq!(seen, [2, 3, 1, 4]);
        assert_eq!(next(mode, FRAME, &list, at, None, false), Some(2));
        assert_eq!(next(mode, FRAME, &list, Some(2), None, true), Some(4));
        assert_eq!(next(mode, FRAME, &list, Some(1), None, true), Some(3));
    }

    #[test]
    fn equal_distances_break_ties_by_angle_from_facing_then_id() {
        // All five units away: ahead, right, behind, left-ahead.
        let list = [c(9, 0., -5.), c(5, 5., 0.), c(7, 0., 5.), c(6, -3., 4.)];
        let ids: Vec<_> = order(AutoTarget::AnyDirection, FRAME, &list)
            .iter()
            .map(|c| c.id)
            .collect();
        assert_eq!(ids, [7, 6, 5, 9]);
        // Same distance and same angle (mirrored): lower id first.
        let mirrored = [c(4, 3., 4.), c(2, -3., 4.)];
        let ids: Vec<_> = order(AutoTarget::AnyDirection, FRAME, &mirrored)
            .iter()
            .map(|c| c.id)
            .collect();
        assert_eq!(ids, [2, 4]);
    }

    #[test]
    fn in_view_mode_drops_candidates_behind_the_camera_and_orders_left_to_right() {
        let list = [c(1, 5., 10.), c(2, 0., -3.), c(3, -5., 10.), c(4, 0., 20.)];
        let ids: Vec<_> = order(AutoTarget::InView, FRAME, &list)
            .iter()
            .map(|c| c.id)
            .collect();
        // The view's right is -x here (the engine's x/z handedness).
        assert_eq!(ids, [1, 4, 3]);
        assert_eq!(
            next(AutoTarget::InView, FRAME, &list, Some(3), None, false),
            Some(1)
        );
        // Only behind the camera: nothing in view to take.
        let behind = [c(2, 0., -3.)];
        assert_eq!(first(AutoTarget::InView, FRAME, &behind, None), None);
        assert_eq!(
            first(AutoTarget::AnyDirection, FRAME, &behind, None),
            Some(2)
        );
    }

    #[test]
    fn in_view_first_pick_falls_back_to_the_camera_view_when_nothing_is_ahead() {
        // Player turned to face -z while the camera still looks along +z.
        let turned = Frame {
            heading: PI,
            yaw: PI,
        };
        let list = [c(1, 0., 10.), c(2, 1., 30.)];
        assert_eq!(first(AutoTarget::InView, turned, &list, None), Some(1));
        let side = Frame {
            heading: FRAC_PI_2,
            yaw: PI,
        };
        // Facing +x: the candidate to the right is "in front" though farther.
        let list = [c(1, -2., 3.), c(2, 6., 6.)];
        assert_eq!(first(AutoTarget::InView, side, &list, None), Some(2));
    }

    #[test]
    fn the_preferred_target_wins_only_when_the_mode_allows_it() {
        let list = [c(1, 0., 10.), c(2, 0., -3.)];
        assert_eq!(
            first(AutoTarget::AnyDirection, FRAME, &list, Some(1)),
            Some(1)
        );
        assert_eq!(
            first(AutoTarget::AnyDirection, FRAME, &list, Some(2)),
            Some(2)
        );
        assert_eq!(first(AutoTarget::InView, FRAME, &list, Some(2)), Some(1));
        assert_eq!(
            first(AutoTarget::AnyDirection, FRAME, &list, Some(77)),
            Some(2)
        );
        assert_eq!(first(AutoTarget::AnyDirection, FRAME, &[], Some(1)), None);
        assert_eq!(
            next(AutoTarget::AnyDirection, FRAME, &[], Some(1), None, false),
            None
        );
    }
}
