//! re728: wall sliding chosen on the presentation side.
//!
//! The host moves the player by the original client's rules (step-up 0.5,
//! glue 0.4, walkable slopes from normal y 0.65, 0.1-unit sweeps with an
//! x-then-z fallback when the whole step is blocked). That fallback slides
//! along walls that run with the world axes but stops dead against a wall
//! at an angle. Rather than change the host's rules (its outcomes feed zone
//! lines, ranges and saves), the viewer probes them on a copy of the player
//! and turns the asked direction along the obstruction. The host still
//! decides every step.
use glam::{Vec2, Vec3};
use std::sync::Arc;
use std::time::{Duration, Instant};
use world_core::collision::{stick_factor, CollisionWorld, Player, Rules};

/// The probe looks this far ahead (two host ticks), by the player's own
/// movement rules: at the Gameplay page's 2x speed it covers twice the
/// ground, as the host's next two ticks do.
pub const PROBE_SECONDS: f32 = 2. / 60.;
/// An intent making at least this share of its full progress is left alone.
pub const FREE_SHARE: f32 = 0.75;
/// A turned intent must gain at least this share over the straight one ...
pub const MIN_GAIN: f32 = 0.1;
/// ... and make at least this share of full progress.
pub const MIN_SHARE: f32 = 0.15;
/// Turns tried, nearest first, each to both sides.
pub const TURNS_DEGREES: [f32; 5] = [15., 30., 45., 60., 75.];

/// The world direction (x, z) a camera-relative intent asks for, the way
/// the host reads it.
pub fn world_direction(input: Vec2, yaw: f32) -> Vec2 {
    let forward = Vec2::new(-yaw.sin(), -yaw.cos());
    let right = Vec2::new(yaw.cos(), -yaw.sin());
    (right * input.x + forward * input.y).normalize_or_zero()
}

/// ENGINE: the longest the search may hold a frame. A step off an edge
/// asks whether its fall lands, and in tight places every turn is tried; on
/// a slow computer that took longer than the frame. Out of time the best turn
/// so far stands, or the intent as asked, which the host slides by itself.
/// (Tests, unoptimised and side by side, take the time they need.)
pub const BUDGET: Duration = Duration::from_millis(if cfg!(test) { 60_000 } else { 2 });

/// Progress along `want` in the probe, or `None` when the probe leaves the
/// ground (a ledge: never steered toward, and never steered away from).
/// `until` as [`Player::probe_step`]'s.
fn progress(
    world: &CollisionWorld,
    player: Player,
    input: Vec2,
    yaw: f32,
    want: Vec2,
    rules: Rules,
    until: Option<Instant>,
) -> Option<f32> {
    let mut probe = player;
    probe.probe_step(world, input, yaw, PROBE_SECONDS, rules, until);
    if probe.motion != world_core::falling::Motion::Grounded {
        return None;
    }
    let moved: Vec3 = probe.position - player.position;
    Some(Vec2::new(moved.x, moved.z).dot(want))
}

/// The intent to send: `input` itself, or `input` turned along whatever
/// blocks it (same length, so walking stays walking).
/// Scale a turned intent so no component exceeds 1: the host refuses any
/// movement component above 1 ("invalid movement intent"). A turned diagonal
/// keyboard input (length √2) would otherwise reach ~1.41 on one axis. The
/// scaled length stays ≥ 1 for run inputs, so the speed step is unchanged;
/// walk inputs (length ≤ 0.9) never need scaling.
pub(crate) fn within_intent_box(v: Vec2) -> Vec2 {
    let m = v.abs().max_element();
    if m > 1. {
        v / m
    } else {
        v
    }
}

/// [`intent_within`] this frame's [`BUDGET`].
pub fn intent(world: &CollisionWorld, player: Player, input: Vec2, yaw: f32, rules: Rules) -> Vec2 {
    intent_within(world, player, input, yaw, rules, Instant::now() + BUDGET)
}

pub fn intent_within(
    world: &CollisionWorld,
    player: Player,
    input: Vec2,
    yaw: f32,
    rules: Rules,
    until: Instant,
) -> Vec2 {
    let factor = stick_factor(input.length());
    let want = world_direction(input, yaw);
    if factor <= 0. || want == Vec2::ZERO {
        return input;
    }
    let full = rules.speed * factor * PROBE_SECONDS;
    let Some(straight) = progress(world, player, input, yaw, want, rules, Some(until)) else {
        return input;
    };
    if straight >= FREE_SHARE * full {
        return input;
    }
    let mut best = (straight.max(0.), input);
    for degrees in TURNS_DEGREES {
        // The most a turned step can gain: the part of it a wall lets
        // through lies on the circle over the step, which reaches this far
        // along the way asked for. No better than the best so far: left out.
        let most = full * (1. + degrees.to_radians().cos()) * 0.5 + 1e-3;
        if most <= best.0 {
            break;
        }
        // Both sides of a turn or neither, so no side is favoured.
        if Instant::now() >= until {
            break;
        }
        // A step off an edge is never steered toward whether its fall would
        // land or not, so the turns do not ask it.
        for sign in [1., -1.] {
            let turned =
                within_intent_box(Vec2::from_angle(sign * degrees.to_radians()).rotate(input));
            let Some(gain) = progress(world, player, turned, yaw, want, rules, None) else {
                continue;
            };
            if gain > best.0 + 1e-4 {
                best = (gain, turned);
            }
        }
    }
    if best.0 >= MIN_SHARE * full && best.0 >= straight.max(0.) + MIN_GAIN * full {
        best.1
    } else {
        input
    }
}

/// The last intent asked for and its answer. Pushed into a wall or a
/// corner the player asks the same in every frame.
#[derive(Default)]
pub struct Last(std::cell::RefCell<Option<(Asked, Vec2)>>);
type Asked = (Arc<CollisionWorld>, Vec3, Vec2, f32, Rules);

impl Last {
    /// [`intent`] for a player on the ground, asked again only when
    /// something it depends on has changed.
    pub fn intent(
        &self,
        world: &Arc<CollisionWorld>,
        player: Player,
        input: Vec2,
        yaw: f32,
        rules: Rules,
    ) -> Vec2 {
        let mut last = self.0.borrow_mut();
        if let Some(((map, at, asked, view, by), answer)) = &*last {
            if Arc::ptr_eq(map, world)
                && (*at, *asked, *view, *by) == (player.position, input, yaw, rules)
            {
                return *answer;
            }
        }
        let answer = intent(world, player, input, yaw, rules);
        *last = Some(((world.clone(), player.position, input, yaw, rules), answer));
        answer
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3Swizzles;

    #[test]
    fn turned_diagonal_stays_inside_the_host_intent_box_at_run_speed() {
        let diagonal = Vec2::new(-1., 1.);
        for degrees in [15f32, 30., 45., 60., 75.] {
            for sign in [1f32, -1.] {
                let raw = Vec2::from_angle(sign * degrees.to_radians()).rotate(diagonal);
                let v = within_intent_box(raw);
                assert!(v.abs().max_element() <= 1. + 1e-6, "{degrees} {sign}: {v}");
                assert!(v.length() >= 1. - 1e-6, "run speed kept: {v}");
            }
        }
        let walk = Vec2::new(0.6, 0.6);
        assert_eq!(within_intent_box(walk), walk);
    }

    fn quad(a: [f32; 3], b: [f32; 3], c: [f32; 3], d: [f32; 3]) -> [[[f32; 3]; 3]; 2] {
        [[a, b, c], [a, c, d]]
    }
    /// A floor with a tall wall along the line x + z = 4 (45° to the axes).
    fn diagonal_wall() -> CollisionWorld {
        let mut tris = quad(
            [-20., 0., -20.],
            [-20., 0., 20.],
            [20., 0., 20.],
            [20., 0., -20.],
        )
        .to_vec();
        tris.extend(quad(
            // Facing the floor's middle: a wall holds from its front.
            [14., 0., -10.],
            [-6., 0., 10.],
            [-6., 4., 10.],
            [14., 4., -10.],
        ));
        CollisionWorld::new(tris)
    }
    fn grounded(world: &CollisionWorld, at: Vec3) -> Player {
        let mut p = Player::new(at);
        // Settle onto the floor.
        p.tick_with_stride(world, Vec2::ZERO, (0., 1.), 1. / 60., &[]);
        p
    }
    /// Run the host's own rules for `seconds` with or without the slide.
    fn run(world: &CollisionWorld, start: Vec3, input: Vec2, yaw: f32, slide: bool) -> Player {
        let mut p = grounded(world, start);
        for _ in 0..120 {
            let asked = if slide {
                intent(world, p, input, yaw, Rules::ORIGINAL)
            } else {
                input
            };
            p.tick_with_stride(world, asked, (yaw, 1.), 1. / 60., &[]);
        }
        p
    }

    #[test]
    fn a_diagonal_wall_slides_instead_of_stopping_dead() {
        let world = diagonal_wall();
        // The wanted direction +X−Z·0.3 meets the 45° wall 62° off its
        // normal: the host's x-then-z fallback only creeps along −Z. Input
        // in camera space for yaw π (forward = +Z).
        let yaw = std::f32::consts::PI;
        let want = Vec2::new(1., -0.3).normalize();
        // camera space: right = (−1, 0), forward = (0, 1) at yaw π.
        let input = Vec2::new(-want.x, want.y);
        assert!((world_direction(input, yaw) - want).length() < 1e-5);
        let start = Vec3::new(0., 0., 0.);
        let plain = run(&world, start, input, yaw, false);
        let slid = run(&world, start, input, yaw, true);
        // Without the slide the player reaches the wall and creeps; with it
        // the player runs on along the wall.
        let plain_far = plain.position.xz().dot(want);
        let slid_far = slid.position.xz().dot(want);
        assert!(
            slid_far > plain_far + 1.,
            "plain {plain_far} slid {slid_far}"
        );
        let along = Vec2::new(1., -1.).normalize();
        assert!(slid.position.xz().dot(along) > plain.position.xz().dot(along) + 2.);
        // It stays on the near side of the wall (x + z < 4) and grounded.
        assert!(slid.position.x + slid.position.z < 4.);
        assert_eq!(slid.motion, world_core::falling::Motion::Grounded);
        assert!((slid.position.y).abs() < 1e-4);
    }

    /// At the Gameplay page's 2x speed the probe runs the player's own
    /// rules: it looks two of the host's (longer) ticks ahead, so the
    /// slide along the same wall carries twice as far, not less far than
    /// the probe at the original's speed allows.
    #[test]
    fn the_slide_keeps_pace_with_a_faster_player() {
        let world = diagonal_wall();
        let yaw = std::f32::consts::PI;
        let want = Vec2::new(1., -0.3).normalize();
        let input = Vec2::new(-want.x, want.y);
        let along = Vec2::new(1., -1.).normalize();
        let far = |rules: Rules, probe: Rules| {
            let mut p = grounded(&world, Vec3::ZERO);
            for _ in 0..40 {
                let asked = intent(&world, p, input, yaw, probe);
                p.tick_with_rules(&world, asked, (yaw, 1.), 1. / 60., &[], rules);
            }
            assert!(p.position.x + p.position.z < 4.);
            assert_eq!(p.motion, world_core::falling::Motion::Grounded);
            p.position.xz().dot(along)
        };
        let fast = Rules {
            speed: 2. * Rules::ORIGINAL.speed,
            ..Rules::ORIGINAL
        };
        let normal = far(Rules::ORIGINAL, Rules::ORIGINAL);
        let paced = far(fast, fast);
        assert!(paced > 1.8 * normal, "normal {normal} paced {paced}");
        // The probe at the original's speed is never better for a fast
        // player than the probe at the player's own.
        assert!(paced + 1e-3 >= far(fast, Rules::ORIGINAL));
    }

    #[test]
    fn open_ground_and_straight_into_a_wall_keep_the_intent() {
        let world = diagonal_wall();
        let p = grounded(&world, Vec3::new(-5., 0., -5.));
        // Free running: unchanged.
        assert_eq!(intent(&world, p, Vec2::Y, 0., Rules::ORIGINAL), Vec2::Y);
        // Walking keeps its length when turned.
        let yaw = std::f32::consts::PI;
        let near = grounded(&world, Vec3::new(1.6, 0., 1.6));
        let walk = Vec2::new(-1., 0.6).normalize() * 0.5;
        let turned = intent(&world, near, walk, yaw, Rules::ORIGINAL);
        assert!((turned.length() - 0.5).abs() < 1e-5);
        // Square into the wall (along its normal): both sides gain the same
        // little, so nothing beats the threshold by much; whichever is
        // chosen it never passes the wall.
        let square = Vec2::new(-1., 1.).normalize();
        let mut q = near;
        for _ in 0..60 {
            let asked = intent(&world, q, square, yaw, Rules::ORIGINAL);
            q.tick_with_stride(&world, asked, (yaw, 1.), 1. / 60., &[]);
        }
        assert!(q.position.x + q.position.z < 4.);
        // Zero and non-finite intents pass through.
        assert_eq!(
            intent(&world, p, Vec2::ZERO, 0., Rules::ORIGINAL),
            Vec2::ZERO
        );
    }

    #[test]
    fn a_slide_never_steers_off_a_ledge() {
        // A raised platform at 0 whose edge drops 3 units, with a wall at
        // 45° meeting the edge: the turn toward the drop is refused.
        let mut tris = quad(
            [-10., 0., -10.],
            [-10., 0., 10.],
            [0., 0., 10.],
            [0., 0., -10.],
        )
        .to_vec();
        tris.extend(quad(
            [0., -3., -10.],
            [0., -3., 10.],
            [10., -3., 10.],
            [10., -3., -10.],
        ));
        tris.extend(quad(
            [0., 0., -10.],
            [0., -3., -10.],
            [0., -3., 10.],
            [0., 0., 10.],
        ));
        let world = CollisionWorld::new(tris);
        let p = grounded(&world, Vec3::new(-0.05, 0., 0.));
        for (input, yaw) in [(Vec2::new(1., 0.), 0.), (Vec2::new(0.7, 0.7), 0.)] {
            let asked = intent(&world, p, input, yaw, Rules::ORIGINAL);
            let mut q = p;
            q.tick_with_stride(&world, asked, (yaw, 1.), PROBE_SECONDS, &[]);
            // Either unchanged (the host decides the fall) or a grounded turn.
            assert!(asked == input || q.motion == world_core::falling::Motion::Grounded);
        }
    }
}
