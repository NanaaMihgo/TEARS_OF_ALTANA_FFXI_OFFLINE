//! Field target selection order (re719, plus the engine's modern order).
//!
//! Which candidate Tab (and the `<st>` sub-target cursor) picks first and
//! where each further press goes. The candidates themselves are chosen by the
//! callers: within the original 50-unit targeting range, in line of sight,
//! visible and selectable. This module only orders them, so the same rules
//! serve Tab and the sub-target cursor.
//!
//! Three orders, chosen by [`Mode`]:
//!
//! - [`AutoTarget::AnyDirection`] (Settings > Controls, Auto-target): every
//!   candidate around the player counts, 360 degrees, including behind the
//!   player and the camera. The first press takes the nearest; further presses
//!   step outward by distance, with the angle from the player's facing as the
//!   tiebreak, and wrap.
//! - [`AutoTarget::InView`] (the original client's rule): the first press
//!   takes the nearest candidate in the front half-space of the player's
//!   facing, else the nearest in front of the camera; further presses step
//!   left to right across the view, and only candidates in front of the camera
//!   take part.
//! - [`Mode::Modern`] (the engine's, and the default for a new settings
//!   file): the closest actor in front of the player is taken first. Every
//!   candidate costs its distance plus a penalty for how far off the middle of
//!   the view it stands ([`OFF_AXIS`], and [`BEHIND`] once past the camera), so
//!   an actor off to the side or behind only wins by being nearer than that.
//!   Nothing is dropped, so Tab still reaches all round — it no longer grabs
//!   something the player cannot see while something is in front of them.
//!
//! Both old orders sort by one term alone (distance, or the bearing across the
//! view), which is what makes them grabby: the nearest actor wins even when it
//! stands behind the camera, and an actor at the far edge of the range counts
//! exactly as much as one underfoot. `Modern` weighs the two terms together,
//! and the engaged or selected target keeps priority through the `preferred`
//! rule in [`first`], so a press of Tab moves on from the target in hand
//! rather than re-picking around it.
use glam::Vec2;
pub use viewer::settings::{AutoTarget, TargetSystem};
use world_core::authority::TARGET_RANGE;

/// Which rules an order follows. `Classic` carries the player's re719 choice.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Mode {
    Classic(AutoTarget),
    /// The engine's weighed order (see the module docs).
    #[default]
    Modern,
}
impl Mode {
    /// The mode `system` asks for, with `classic` as its re719 choice.
    pub fn of(system: TargetSystem, classic: AutoTarget) -> Self {
        match system {
            TargetSystem::Classic => Self::Classic(classic),
            TargetSystem::Modern => Self::Modern,
        }
    }
}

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
    /// The view's forward and its screen-right: the presented view is
    /// mirrored (`renderer::perspective`), so screen-right is the engine's
    /// -X side of the view.
    fn view(self) -> (Vec2, Vec2) {
        let (sin, cos) = self.yaw.sin_cos();
        (Vec2::new(-sin, -cos), Vec2::new(-cos, sin))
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

// ENGINE-AUTHORED: the three numbers below are the engine's own choice. The
// install keeps no targeting rules of its own to derive them from.
/// What an actor standing at right angles to the view costs, in units. The
/// modern cost is read in units, so this is literally "how much further off to
/// the side an actor may stand before the one in front of the player is taken
/// first": a candidate dead ahead at 20 units beats one at right angles
/// anywhere within 5 units. Half that angle (45 degrees off) costs half as
/// much again.
pub const OFF_AXIS: f32 = 15.;
/// What an actor behind the camera costs, in units, on top of [`OFF_AXIS`].
/// Large enough that anything in front of the camera is taken first, small
/// enough that Tab still reaches behind the player when nothing is in front of
/// them: an actor underfoot behind the player still beats one 40 units ahead.
pub const BEHIND: f32 = 25.;
/// How far behind the camera's half-space a candidate has to be before
/// [`BEHIND`] applies. Without this margin a candidate at exactly right angles
/// counts as behind only because the view's forward vector carries the
/// rounding of its sine (about 1e-16).
pub const BEHIND_MARGIN: f32 = 1e-3;
/// The resolution the modern order compares costs at, in units. Costs are
/// rounded to this step before they are compared, so two candidates that
/// differ only by the last bits of the float (mirror images either side of the
/// view, say) fall through to the distance and id tiebreaks instead of
/// reordering the list on every frame.
pub const COST_STEP: f32 = 1e-3;

/// `candidate`'s cost under [`Mode::Modern`], in units: lower is better.
///
/// The cost is the actor's distance plus a penalty for how far off the middle
/// of the view it stands — nothing for one dead ahead, [`OFF_AXIS`] for one at
/// right angles, and [`BEHIND`] more for one behind the camera. Reading it in
/// units keeps the two terms comparable instead of weighed against each other:
/// the closest actor in front of the player wins, and an actor off to the side
/// or behind has to be nearer by more than its penalty to be taken first.
pub fn score(frame: Frame, candidate: Candidate) -> f32 {
    let d = candidate.offset.length();
    let (forward, _) = frame.view();
    let cos = if d > 0. {
        (candidate.offset.dot(forward) / d).clamp(-1., 1.)
    } else {
        1.
    };
    let aim = (cos.acos() / std::f32::consts::FRAC_PI_2).clamp(0., 1.);
    let mut cost = d.min(TARGET_RANGE) + OFF_AXIS * aim;
    if cos < -BEHIND_MARGIN {
        cost += BEHIND;
    }
    cost
}

/// `cost` in the steps the modern order compares at ([`COST_STEP`]).
fn step(cost: f32) -> i32 {
    (cost / COST_STEP).round() as i32
}

/// The cycle order of `candidates` under `mode`. In view-only mode the
/// candidates behind the camera are dropped; the modern order keeps them and
/// puts them last. The order is absolute — it does not depend on the current
/// selection — so a further press always moves on instead of returning to the
/// target that was just left.
pub fn order(mode: Mode, frame: Frame, candidates: &[Candidate]) -> Vec<Candidate> {
    let mut list: Vec<Candidate> = match mode {
        Mode::Classic(AutoTarget::AnyDirection) | Mode::Modern => candidates.to_vec(),
        Mode::Classic(AutoTarget::InView) => candidates
            .iter()
            .copied()
            .filter(|c| frame.in_view(c.offset))
            .collect(),
    };
    match mode {
        Mode::Classic(AutoTarget::AnyDirection) => list.sort_by(|a, b| {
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
        Mode::Classic(AutoTarget::InView) => list.sort_by(|a, b| {
            frame
                .bearing(a.offset)
                .total_cmp(&frame.bearing(b.offset))
                .then(a.id.cmp(&b.id))
        }),
        Mode::Modern => list.sort_by(|a, b| {
            step(score(frame, *a))
                .cmp(&step(score(frame, *b)))
                .then(
                    a.offset
                        .length_squared()
                        .total_cmp(&b.offset.length_squared()),
                )
                .then(a.id.cmp(&b.id))
        }),
    }
    list
}

/// The first pick with nothing selected. `preferred` (the engaged opponent,
/// or for the sub-target cursor the current target) wins when it is a
/// candidate the mode allows.
pub fn first(
    mode: Mode,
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
        Mode::Classic(AutoTarget::AnyDirection) => allowed.first().map(|c| c.id),
        // The original's nearest in front of the player's facing (any
        // camera), else the nearest the camera sees.
        Mode::Classic(AutoTarget::InView) => {
            nearest(&mut candidates.iter().filter(|c| frame.in_front(c.offset)))
                .or_else(|| nearest(&mut allowed.iter()))
        }
        // The best score: what the player is looking at first, the nearest of
        // those ahead of it, and anything else only when nothing scores better.
        Mode::Modern => allowed.first().map(|c| c.id),
    }
}

/// The pick after `current` (or before it, `reverse`); with no current
/// selection in the order, the [`first`] pick.
#[cfg(test)]
pub fn next(
    mode: Mode,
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
    fn any() -> Mode {
        Mode::Classic(AutoTarget::AnyDirection)
    }
    fn in_view() -> Mode {
        Mode::Classic(AutoTarget::InView)
    }
    fn ids(list: &[Candidate]) -> Vec<u32> {
        list.iter().map(|c| c.id).collect()
    }

    #[test]
    fn any_direction_picks_the_nearest_even_behind_player_and_camera() {
        let list = [c(1, 0., 10.), c(2, 0., -3.), c(3, 8., 0.)];
        assert_eq!(first(any(), FRAME, &list, None), Some(2));
        // The original rule keeps to the front.
        assert_eq!(first(in_view(), FRAME, &list, None), Some(3));
    }

    #[test]
    fn any_direction_cycles_outward_by_distance_and_wraps_both_ways() {
        let list = [c(1, 0., 10.), c(2, 0., -3.), c(3, 8., 0.), c(4, -20., -20.)];
        let mode = any();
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
        assert_eq!(ids(&order(any(), FRAME, &list)), [7, 6, 5, 9]);
        // Same distance and same angle (mirrored): lower id first.
        let mirrored = [c(4, 3., 4.), c(2, -3., 4.)];
        assert_eq!(ids(&order(any(), FRAME, &mirrored)), [2, 4]);
    }

    #[test]
    fn in_view_mode_drops_candidates_behind_the_camera_and_orders_left_to_right() {
        let list = [c(1, 5., 10.), c(2, 0., -3.), c(3, -5., 10.), c(4, 0., 20.)];
        // The screen's right is +x here: the view looks along +z and the
        // presented view is mirrored (`renderer::perspective`).
        assert_eq!(ids(&order(in_view(), FRAME, &list)), [3, 4, 1]);
        assert_eq!(next(in_view(), FRAME, &list, Some(1), None, false), Some(3));
        // Only behind the camera: nothing in view to take.
        let behind = [c(2, 0., -3.)];
        assert_eq!(first(in_view(), FRAME, &behind, None), None);
        assert_eq!(first(any(), FRAME, &behind, None), Some(2));
    }

    #[test]
    fn in_view_first_pick_falls_back_to_the_camera_view_when_nothing_is_ahead() {
        // Player turned to face -z while the camera still looks along +z.
        let turned = Frame {
            heading: PI,
            yaw: PI,
        };
        let list = [c(1, 0., 10.), c(2, 1., 30.)];
        assert_eq!(first(in_view(), turned, &list, None), Some(1));
        let side = Frame {
            heading: FRAC_PI_2,
            yaw: PI,
        };
        // Facing +x: the candidate to the right is "in front" though farther.
        let list = [c(1, -2., 3.), c(2, 6., 6.)];
        assert_eq!(first(in_view(), side, &list, None), Some(2));
    }

    #[test]
    fn the_preferred_target_wins_only_when_the_mode_allows_it() {
        let list = [c(1, 0., 10.), c(2, 0., -3.)];
        assert_eq!(first(any(), FRAME, &list, Some(1)), Some(1));
        assert_eq!(first(any(), FRAME, &list, Some(2)), Some(2));
        assert_eq!(first(in_view(), FRAME, &list, Some(2)), Some(1));
        assert_eq!(first(any(), FRAME, &list, Some(77)), Some(2));
        assert_eq!(first(any(), FRAME, &[], Some(1)), None);
        assert_eq!(next(any(), FRAME, &[], Some(1), None, false), None);
        // The modern order honours the engaged target the same way, even when
        // the order would put something else first.
        assert_eq!(first(Mode::Modern, FRAME, &list, Some(2)), Some(2));
        assert_eq!(first(Mode::Modern, FRAME, &list, Some(77)), Some(1));
    }

    #[test]
    fn the_mode_follows_the_target_system_and_its_classic_choice() {
        assert_eq!(
            Mode::of(TargetSystem::Modern, AutoTarget::InView),
            Mode::Modern
        );
        assert_eq!(
            Mode::of(TargetSystem::Classic, AutoTarget::InView),
            Mode::Classic(AutoTarget::InView)
        );
        assert_eq!(
            Mode::of(TargetSystem::Classic, AutoTarget::AnyDirection),
            Mode::Classic(AutoTarget::AnyDirection)
        );
    }

    /// The complaint the modern order answers: with something in the view, Tab
    /// must not take what is behind the camera just because it is nearer.
    #[test]
    fn modern_takes_what_the_view_shows_over_what_is_nearest() {
        let list = [c(1, 0., 12.), c(2, 0., -3.)];
        assert_eq!(
            first(any(), FRAME, &list, None),
            Some(2),
            "fixture: the old rule grabs the one behind"
        );
        assert_eq!(first(Mode::Modern, FRAME, &list, None), Some(1));
        // A nearer actor at the edge of the view still beats a distant one
        // dead ahead.
        let list = [c(1, 0., 45.), c(2, 3., 5.)];
        assert_eq!(first(Mode::Modern, FRAME, &list, None), Some(2));
        // And a nearer one in the view wins outright.
        let list = [c(1, 0., 30.), c(2, 0., 6.)];
        assert_eq!(first(Mode::Modern, FRAME, &list, None), Some(2));
    }

    /// Any direction stays reachable: the modern order only demotes the actors
    /// behind the camera, it does not drop them the way `InView` does.
    #[test]
    fn modern_orders_the_actors_behind_the_camera_last_but_keeps_them() {
        let list = [c(1, 0., -4.), c(2, 0., 20.), c(3, -1., 3.)];
        assert_eq!(ids(&order(Mode::Modern, FRAME, &list)), [3, 2, 1]);
        // With nothing in front of the camera, the nearest behind it answers.
        let behind = [c(7, 0., -4.), c(8, 0., -20.)];
        assert_eq!(first(Mode::Modern, FRAME, &behind, None), Some(7));
        assert_eq!(
            first(in_view(), FRAME, &behind, None),
            None,
            "the original rule has no answer"
        );
        // Cycling past the front half-space reaches it and wraps.
        let mut at = None;
        let mut seen = vec![];
        for _ in 0..list.len() {
            at = next(Mode::Modern, FRAME, &list, at, None, false);
            seen.push(at.unwrap());
        }
        assert_eq!(seen, [3, 2, 1]);
        assert_eq!(next(Mode::Modern, FRAME, &list, at, None, false), Some(3));
        assert_eq!(
            next(Mode::Modern, FRAME, &list, Some(3), None, true),
            Some(1)
        );
    }

    /// A press of Tab moves on from the target in hand: the order does not
    /// depend on the selection, so the pick cannot bounce between the two
    /// best candidates.
    #[test]
    fn modern_cycles_forward_from_the_current_target_instead_of_re_picking() {
        let list = [c(1, 0., 20.), c(2, 0., 19.5), c(3, 0., 4.)];
        let mut at = None;
        let mut seen = vec![];
        for _ in 0..list.len() {
            at = next(Mode::Modern, FRAME, &list, at, None, false);
            seen.push(at.unwrap());
        }
        assert_eq!(seen, [3, 2, 1]);
        assert_eq!(next(Mode::Modern, FRAME, &list, at, None, false), Some(3));
        assert_eq!(
            next(Mode::Modern, FRAME, &list, Some(3), None, true),
            Some(1)
        );
    }

    /// Mirror-image candidates must not wobble the selection: equal scores are
    /// broken by distance, then by id, so the order is the same every frame
    /// and in both directions.
    #[test]
    fn modern_breaks_equal_scores_by_distance_then_id() {
        let list = [c(4, 3., 4.), c(2, -3., 4.)];
        assert_eq!(ids(&order(Mode::Modern, FRAME, &list)), [2, 4]);
        // Far out but mirror-imaged: still the lower id first.
        let far = [c(9, 20., 20.), c(5, -20., 20.)];
        assert_eq!(ids(&order(Mode::Modern, FRAME, &far)), [5, 9]);
    }

    /// The modern cost is read in units: an actor's distance plus what its
    /// place in the view costs, nothing more.
    #[test]
    fn the_modern_cost_is_distance_plus_the_view_penalty() {
        let ahead = score(FRAME, c(1, 0., 10.));
        assert!((ahead - 10.).abs() < 1e-4, "dead ahead costs its distance");
        assert!((score(FRAME, c(1, 0., 20.)) - 20.).abs() < 1e-4);
        assert!(
            (score(FRAME, c(1, 0., 0.)) - 0.).abs() < 1e-6,
            "standing on it is free"
        );
        // Right angles cost OFF_AXIS on top of the distance ...
        let side = score(FRAME, c(1, 10., 0.));
        assert!((side - (10. + OFF_AXIS)).abs() < 1e-3, "{side}");
        // ... half of it at half the angle ...
        let half = score(FRAME, c(1, 10. * 0.5_f32.sqrt(), 10. * 0.5_f32.sqrt()));
        assert!((half - (10. + OFF_AXIS * 0.5)).abs() < 1e-3, "{half}");
        // ... and BEHIND more once past the camera.
        let behind = score(FRAME, c(1, 0., -10.));
        assert!(
            (behind - (10. + OFF_AXIS + BEHIND)).abs() < 1e-3,
            "{behind}"
        );
        // The distance is capped at the targeting range the callers filter to,
        // so nothing an order sees can cost more than an actor at the edge.
        let far = score(FRAME, c(1, 0., TARGET_RANGE * 3.));
        assert!((far - TARGET_RANGE).abs() < 1e-3, "{far}");
    }

    /// The rule itself: with the same angle, the nearer actor wins; and an
    /// actor in the view beats a nearer one off to the side.
    #[test]
    fn modern_takes_the_closest_actor_in_front_of_the_player() {
        let ahead = [c(1, 0., 30.), c(2, 0., 12.), c(3, 0., 21.)];
        assert_eq!(ids(&order(Mode::Modern, FRAME, &ahead)), [2, 3, 1]);
        // At right angles the view penalty is OFF_AXIS, so the actor in front
        // is taken unless the one beside is nearer by more than that: 2 units
        // at the player's elbow beats one 20 units ahead ...
        let list = [c(1, 0., 20.), c(2, 2., 0.)];
        assert_eq!(first(Mode::Modern, FRAME, &list, None), Some(2));
        // ... and the same actor 6 units out (outside the 20 - OFF_AXIS
        // margin) loses to it ...
        let list = [c(1, 0., 20.), c(2, 6., 0.)];
        assert_eq!(first(Mode::Modern, FRAME, &list, None), Some(1));
        // ... while a nearer one in the view always wins.
        let list = [c(1, 6., 12.), c(2, 0., 30.)];
        assert_eq!(first(Mode::Modern, FRAME, &list, None), Some(1));
    }
}
