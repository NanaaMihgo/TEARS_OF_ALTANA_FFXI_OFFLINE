//! re895: the target-lock camera and the target cursor, presented smoothly.
//!
//! Presentation only. The lock (re719) still sets the camera yaw the host
//! steers by to the exact bearing toward the target each frame (so strafing
//! and circling keep the host's rules); this module draws the view from the
//! *drawn* positions (re880/re891 [`super::tick_lerp`]) instead, through
//! critically damped springs that are exact per step, so every frame rate
//! gives the same path:
//! - the drawn bearing follows the bearing from the drawn player to the
//!   drawn target ([`TURN`]); a new target is framed in about 0.2 s;
//! - right beside the target (horizontal distance under [`NEAR`]) the
//!   bearing turns proportionally more slowly, and under [`HOLD`] it is
//!   held, so circling or brushing past the target does not whip the view;
//! - the close-lock side angle and its minimum distance ease in and out
//!   ([`FRAME`]) instead of appearing at once on lock and vanishing on
//!   release;
//! - when the lock ends the free camera continues from the drawn bearing
//!   (plus any turn the player gave since), so a release never snaps.
//!
//! [`Glide`] moves the target cursor from the old target to a new one over
//! [`GLIDE`] seconds instead of jumping.
use super::follow_camera::{critically_damped, wrap, MAX_FRAME_TICKS, TICKS_PER_SECOND};
use glam::{Vec2, Vec3};

/// Smoothing time (seconds) of the drawn lock bearing: a new target is
/// within 5 % of framed after about 0.2 s (2.37 × this), and a steadily
/// circling view trails the exact bearing by this × its turn rate.
pub const TURN: f32 = 0.085;
/// Nearer than this horizontal distance to the target the bearing turns
/// proportionally more slowly ...
pub const NEAR: f32 = 2.5;
/// ... at most this many times more slowly ...
pub const NEAR_SLOWEST: f32 = 6.;
/// ... and nearer than this it is held where it is.
pub const HOLD: f32 = 0.3;
/// Right beside the target the drawn bearing turns no faster than this
/// (rad/s); the ceiling rises as `1 / (1 − distance / NEAR)` and is gone
/// from [`NEAR`] out, so a tight circle or a brush past the target never
/// spins the view (at 0.6 units it is about 3.9 rad/s).
pub const NEAR_MAX_TURN: f32 = 3.;
/// The drawn bearing never trails the lock's by more than this (radians):
/// a circle faster than [`NEAR_MAX_TURN`] keeps the view turning its way.
const MAX_LAG: f32 = 0.9 * std::f32::consts::PI;
/// Smoothing time (seconds) of the close-lock side angle and minimum
/// distance easing in and out.
pub const FRAME: f32 = 0.1;
/// The close-lock side angle at [`SIDE_REACH`] and nearer (re719: a
/// straight rear view puts a nearby opponent behind the avatar).
pub const SIDE_ANGLE: f32 = 40.;
/// The side angle fades as `SIDE_REACH / distance` beyond this.
pub const SIDE_REACH: f32 = 4.;
/// The locked eye keeps at least this distance (presentation only).
pub const MIN_DISTANCE: f32 = 4.;
/// A spring this close to rest is settled.
const SETTLED: f32 = 1e-4;
/// The target cursor glides to a new target over this many seconds.
pub const GLIDE: f32 = 0.12;

/// re719's close-lock side angle (radians, before the viewport's aspect
/// factor) for a target `distance` away.
pub fn side_angle(distance: f32) -> f32 {
    SIDE_ANGLE.to_radians() * (SIDE_REACH / distance.max(SIDE_REACH))
}

/// Where the lock aims this frame, from drawn positions.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aim {
    /// The camera bearing that puts the target ahead of the player (the eye
    /// opposite it); `None` when the two are too close to tell ([`HOLD`]).
    pub bearing: Option<f32>,
    /// Horizontal distance between them.
    pub flat: f32,
    /// The close-lock side angle ([`side_angle`]).
    pub side: f32,
}
impl Aim {
    pub fn between(player: Vec3, target: Vec3) -> Self {
        let delta = target - player;
        let flat = Vec2::new(delta.x, delta.z).length();
        Self {
            bearing: (flat.is_finite() && flat > HOLD).then(|| (-delta.x).atan2(-delta.z)),
            flat: if flat.is_finite() { flat } else { 0. },
            side: side_angle(if delta.is_finite() {
                delta.length()
            } else {
                0.
            }),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Spring {
    x: f32,
    v: f32,
}
impl Spring {
    fn toward(self, target: f32, smooth: f32, dt: f32) -> Self {
        let (x, v) = critically_damped(self.x, self.v, target, smooth, dt);
        if (x - target).abs() < SETTLED && v.abs() < SETTLED {
            Self { x: target, v: 0. }
        } else {
            Self { x, v }
        }
    }
    /// Toward `target`, no faster than `max` per second.
    fn capped(self, target: f32, smooth: f32, max: f32, dt: f32) -> Self {
        let mut s = self.toward(target, smooth, dt);
        if max.is_finite() {
            s.x = self.x + (s.x - self.x).clamp(-max * dt, max * dt);
            s.v = s.v.clamp(-max, max);
        }
        s
    }
}

/// The drawn lock view beside the saved camera yaw.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LockView {
    /// The drawn bearing while locked; `None` when free.
    yaw: Option<Spring>,
    /// The bearing it heads for, unwrapped beside it (so a view that trails
    /// a fast circle keeps turning the same way rather than reversing).
    goal: f32,
    /// The close-lock side angle (radians, before the aspect factor).
    side: Spring,
    /// How much of the close-lock minimum distance applies (0-1).
    reach: Spring,
    /// The yaw the lock last set (the host's steering bearing).
    raw: f32,
    /// The free camera's last yaw: a new lock turns from there.
    free: Option<f32>,
}
impl LockView {
    /// Travel, respawn, first person: start over.
    pub fn reset(&mut self) {
        *self = Self::default();
    }
    /// The lock set the camera yaw to `yaw` (between camera frames).
    pub fn set_raw(&mut self, yaw: f32) {
        if self.yaw.is_some() && yaw.is_finite() {
            self.raw = yaw;
        }
    }
    /// One camera frame of `dt` seconds. `yaw` is the camera yaw now (the
    /// lock's exact bearing while locked, the free camera's otherwise),
    /// `aim` the lock from drawn positions (`None` when free), `smoothing`
    /// the Settings scale (0 snaps). Returns the yaw the camera continues
    /// from: `yaw` itself, except on the frame a lock ends, when it is the
    /// drawn bearing plus any turn given since the lock last set it.
    pub fn step(&mut self, dt: f32, yaw: f32, aim: Option<Aim>, smoothing: f32) -> f32 {
        let dt = if dt.is_finite() {
            dt.clamp(0., MAX_FRAME_TICKS / TICKS_PER_SECOND)
        } else {
            0.
        };
        let s = if smoothing.is_finite() {
            smoothing.max(0.)
        } else {
            1.
        };
        match aim.filter(|_| yaw.is_finite()) {
            Some(aim) => {
                let (start, goal) = match self.yaw {
                    Some(p) => (p, self.goal),
                    None => {
                        let x = self.free.filter(|f| f.is_finite()).unwrap_or(yaw);
                        (Spring { x, v: 0. }, x)
                    }
                };
                let goal = aim.bearing.map_or(goal, |b| goal + wrap(b - goal));
                let goal = start.x + (goal - start.x).clamp(-MAX_LAG, MAX_LAG);
                let near = (NEAR / aim.flat.max(1e-3)).clamp(1., NEAR_SLOWEST);
                let max = if aim.flat < NEAR && s > 0. {
                    NEAR_MAX_TURN / (1. - aim.flat / NEAR).max(1e-3)
                } else {
                    f32::INFINITY
                };
                let mut next = start.capped(goal, TURN * s * near, max, dt);
                // Keep both near [-π, π) together.
                let shift = next.x - wrap(next.x);
                next.x -= shift;
                self.goal = goal - shift;
                self.yaw = Some(next);
                self.side = self.side.toward(aim.side, FRAME * s, dt);
                self.reach = self.reach.toward(1., FRAME * s, dt);
                self.raw = yaw;
                self.free = None;
                yaw
            }
            None => {
                let yaw = match self.yaw.take() {
                    Some(p) if yaw.is_finite() => wrap(p.x + wrap(yaw - self.raw)),
                    _ => yaw,
                };
                self.side = self.side.toward(0., FRAME * s, dt);
                self.reach = self.reach.toward(0., FRAME * s, dt);
                self.free = Some(yaw);
                yaw
            }
        }
    }
    /// Whether a lock view has been drawn since the lock began.
    pub fn presented(&self) -> bool {
        self.yaw.is_some()
    }
    /// The drawn bearing (`yaw` when free), the side angle (before the
    /// aspect factor) and the weight of the close-lock minimum distance.
    pub fn view(&self, yaw: f32) -> (f32, f32, f32) {
        (
            self.yaw.map_or(yaw, |p| p.x),
            self.side.x,
            self.reach.x.clamp(0., 1.),
        )
    }
}

/// The eye distance with `reach` of the close-lock minimum applied.
pub fn locked_distance(distance: f32, reach: f32) -> f32 {
    distance + reach * (MIN_DISTANCE - distance).max(0.)
}

/// The target cursor's glide between targets.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Glide {
    id: Option<u32>,
    from: Option<Vec3>,
    t: f32,
    last: Option<Vec3>,
}
impl Glide {
    /// Where the cursor over target `id`, anchored at `point` this frame,
    /// is drawn after `dt` seconds. A first target shows at once; a new
    /// target is glided to from where the cursor was, with a smooth start
    /// and stop.
    pub fn step(&mut self, target: Option<(u32, Vec3)>, dt: f32) -> Option<Vec3> {
        let Some((id, point)) = target.filter(|(_, p)| p.is_finite()) else {
            *self = Self::default();
            return None;
        };
        if self.id != Some(id) {
            self.from = self.last;
            self.t = 0.;
            self.id = Some(id);
        }
        let dt = if dt.is_finite() {
            dt.clamp(0., 0.1)
        } else {
            0.
        };
        self.t = (self.t + dt).min(GLIDE);
        let out = match self.from {
            Some(from) if self.t < GLIDE => {
                let u = self.t / GLIDE;
                from.lerp(point, u * u * (3. - 2. * u))
            }
            _ => {
                self.from = None;
                point
            }
        };
        self.last = Some(out);
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::super::tick_lerp::{Presenter, TICK};
    use super::*;

    const TARGET: u32 = 0x0100_0042;
    const RATES: [f32; 4] = [30., 60., 144., 240.];

    /// One simulated frame of a 60 Hz host seen by the drawn presenter.
    struct Frame {
        now: f64,
        dt: f32,
        /// The lock's exact bearing from the host positions (the old view).
        raw: f32,
        /// The drawn bearing.
        drawn: f32,
        /// The drawn eye (6 behind the drawn player along the drawn view).
        eye: Vec3,
    }

    /// Run `seconds` at `hz` frames against a 60 Hz host whose player is at
    /// `player(t)` and actors at `actors[k](t)` (t: host seconds), locked
    /// from `lock_at` (free and facing yaw 0 before it) on the actor
    /// `pick(t)` names (t: frame seconds; a Tab press is read in a frame).
    fn run(
        hz: f32,
        seconds: f32,
        lock_at: f64,
        player: &dyn Fn(f64) -> Vec3,
        actors: &[&dyn Fn(f64) -> Vec3],
        pick: &dyn Fn(f64) -> usize,
    ) -> Vec<Frame> {
        let mut presenter = Presenter::default();
        let mut view = LockView::default();
        let mut out = Vec::new();
        let mut yaw = 0.;
        for i in 0..=(hz * seconds) as usize {
            let now = 5. + i as f64 / f64::from(hz);
            // The host thread's tick, a little out of phase with the frames.
            let tick = ((now - 0.004) / TICK).floor() as u64;
            let at = tick as f64 * TICK - 5.;
            let p = player(at);
            let hosts: Vec<Vec3> = actors.iter().map(|a| a(at)).collect();
            let keys = (0..hosts.len() as u32).map(|k| TARGET + k);
            presenter.observe_all(tick, p, keys.zip(hosts.iter().copied()), now);
            let k = pick(now - 5.);
            let t = hosts[k];
            let (dp, dtg) = (
                presenter.position(p),
                presenter.actor_position(TARGET + k as u32, t),
            );
            let locked = now - 5. >= lock_at;
            let delta = t - p;
            if locked {
                yaw = (-delta.x).atan2(-delta.z);
            }
            let aim = locked.then(|| Aim::between(dp, dtg));
            let dt = if i == 0 { 0. } else { 1. / hz };
            yaw = view.step(dt, yaw, aim, 1.);
            let (drawn, side, _) = view.view(yaw);
            let dir = Vec3::new((drawn + side).sin(), 0.3, (drawn + side).cos());
            out.push(Frame {
                now: now - 5.,
                dt,
                raw: yaw,
                drawn,
                eye: dp + dir * 6.,
            });
        }
        out
    }

    /// Per-frame turn rate (rad/s) of a bearing series.
    fn rates(frames: &[Frame], pick: fn(&Frame) -> f32) -> Vec<f32> {
        frames
            .windows(2)
            .map(|w| wrap(pick(&w[1]) - pick(&w[0])) / w[1].dt)
            .collect()
    }

    /// The largest change of rate between consecutive frames, per second
    /// (the bounded second difference).
    fn worst_jerk(rates: &[f32], dt: f32) -> f32 {
        rates
            .windows(2)
            .map(|w| (w[1] - w[0]).abs() / dt)
            .fold(0., f32::max)
    }

    fn at(frames: &[Frame], t: f64) -> &Frame {
        frames
            .iter()
            .min_by(|a, b| (a.now - t).abs().total_cmp(&(b.now - t).abs()))
            .unwrap()
    }

    /// Circling a target at 5 u/s on a 3-unit radius (about 1.67 rad/s)
    /// while it drifts: the drawn bearing and eye turn at a steady rate at
    /// every frame rate (no spikes at tick boundaries), where the exact
    /// lock bearing from host positions steps with each host tick.
    #[test]
    fn circling_a_locked_target_turns_the_view_smoothly_at_every_frame_rate() {
        let (r, speed) = (3., 5.);
        let w = speed / r;
        let target = |t: f64| Vec3::new(0.4 * t as f32, 0., 0.);
        let player = |t: f64| {
            let a = w * t as f32;
            target(t) + Vec3::new(r * a.sin(), 0., r * a.cos())
        };
        let mut finals = Vec::new();
        for hz in RATES {
            let frames = run(hz, 4., 0., &player, &[&target], &|_| 0);
            let settled = &frames[(hz * 1.) as usize..];
            let drawn = rates(settled, |f| f.drawn);
            for (i, v) in drawn.iter().enumerate() {
                assert!(
                    (v.abs() - w).abs() < 0.25,
                    "{hz} fps frame {i}: drawn turn {v} rad/s, circling {w}"
                );
            }
            let jerk = worst_jerk(&drawn, 1. / hz);
            assert!(jerk < 6., "{hz} fps: drawn turn-rate change {jerk} rad/s²");
            // The eye moves at a steady speed too.
            let eye: Vec<f32> = settled
                .windows(2)
                .map(|f| f[1].eye.distance(f[0].eye) / f[1].dt)
                .collect();
            let eye_jerk = eye
                .windows(2)
                .map(|e| (e[1] - e[0]).abs() * hz)
                .fold(0., f32::max);
            assert!(eye_jerk < 30., "{hz} fps: eye speed change {eye_jerk} u/s²");
            // The old view (the host bearing every frame) steps: above 60
            // fps some frames see no tick (no turn) and others a whole one.
            if hz > 60. {
                let raw = rates(settled, |f| f.raw);
                let raw_jerk = worst_jerk(&raw, 1. / hz);
                assert!(raw_jerk > 20. * jerk, "{hz} fps raw {raw_jerk} vs {jerk}");
            }
            finals.push((hz, [2., 3., 4.].map(|t| at(&frames, t).drawn)));
        }
        // The same path at every frame rate.
        let (_, reference) = finals[1];
        for (hz, got) in &finals {
            for (a, b) in got.iter().zip(reference) {
                assert!(wrap(a - b).abs() < 0.02, "{hz} fps: {a} vs 60 fps {b}");
            }
        }
    }

    /// Circling right beside the target (0.6 units) and walking straight
    /// through it: the exact bearing whips round by up to half a turn per
    /// tick; the drawn one never turns faster than a steady ceiling.
    #[test]
    fn circling_or_passing_right_beside_the_target_does_not_whip_the_view() {
        let target = |_: f64| Vec3::ZERO;
        let tight = |t: f64| {
            let a = 8. * t as f32;
            Vec3::new(0.6 * a.sin(), 0., 0.6 * a.cos())
        };
        let through = |t: f64| Vec3::new(0.05, 0., -3. + 5. * (t as f32 - 0.5).max(0.));
        for hz in RATES {
            // Circling at 0.6: the view turns at the near ceiling. Walking
            // through: the target ends up behind, so the view swings round,
            // but over about half a second, not in one tick.
            for (name, path, limit, bend) in [
                ("tight", &tight as &dyn Fn(f64) -> Vec3, 4.5, 60.),
                ("through", &through, 12., 150.),
            ] {
                let frames = run(hz, 2., 0., path, &[&target], &|_| 0);
                // From 0.3 s, once the lock has taken up the turn.
                let drawn = rates(&frames[(0.3 * hz) as usize..], |f| f.drawn);
                let fastest = drawn.iter().fold(0., |m: f32, v| m.max(v.abs()));
                assert!(fastest < limit, "{name} at {hz} fps: {fastest} rad/s");
                let jerk = worst_jerk(&drawn, 1. / hz);
                assert!(jerk < bend, "{name} at {hz} fps: {jerk} rad/s²");
                let raw = rates(&frames[1..], |f| f.raw);
                let whip = raw.iter().fold(0., |m: f32, v| m.max(v.abs()));
                assert!(whip > 1.5 * fastest, "{name} at {hz} fps: raw {whip}");
            }
        }
    }

    /// Selecting, switching (Tab) and clearing a target: the view turns to
    /// frame it from where it was, without a step, settles in about 0.2 s
    /// without overshoot, and follows the same path at every frame rate.
    #[test]
    fn target_switching_eases_the_view_at_every_frame_rate() {
        let a = Vec3::new(0., 0., -5.);
        let b = Vec3::new(-4.5, 0., 2.);
        let (at_a, at_b) = (move |_: f64| a, move |_: f64| b);
        let player = |_: f64| Vec3::ZERO;
        let bearing_b = (-b.x).atan2(-b.z);
        let mut paths = Vec::new();
        for hz in RATES {
            let frames = run(hz, 1.6, 0.4, &player, &[&at_a, &at_b], &|t| {
                usize::from(t >= 1.)
            });
            let rates = rates(&frames, |f| f.drawn);
            // No frame turns faster than the spring's peak (no step).
            let fastest = rates.iter().fold(0., |m: f32, v| m.max(v.abs()));
            assert!(fastest < 20., "{hz} fps: {fastest} rad/s");
            assert!(worst_jerk(&rates, 1. / hz) < 2000., "{hz} fps");
            // Settled within 5 % of the turn by 0.25 s after the switch, and
            // never past it.
            let turn = wrap(bearing_b - at(&frames, 0.95).drawn).abs();
            // The first frame after the switch starts the turn gently (even
            // a 30 fps frame covers under a fifth of it).
            let first = frames.iter().position(|f| f.now >= 1.).unwrap();
            let moved = wrap(frames[first].drawn - frames[first - 1].drawn).abs();
            assert!(moved < 0.2 * turn, "{hz} fps: {moved} of {turn}");
            let settled = wrap(bearing_b - at(&frames, 1.25).drawn).abs();
            assert!(settled < 0.05 * turn, "{hz} fps: {settled} of {turn}");
            for f in frames.iter().filter(|f| f.now > 1.) {
                let left = wrap(bearing_b - f.drawn);
                assert!(left >= -1e-3 * turn, "{hz} fps overshoot {left}");
            }
            // Times every frame rate draws a frame at.
            let times = [0.5, 2. / 3., 7. / 6., 4. / 3.];
            paths.push((hz, times.map(|t| at(&frames, t).drawn)));
        }
        // The same path at every frame rate (within what one 30 fps frame
        // of seeing the key press late can shift).
        let (_, reference) = paths[1];
        for (hz, got) in &paths {
            for (x, y) in got.iter().zip(reference) {
                assert!(wrap(x - y).abs() < 0.06, "{hz} fps: {x} vs {y}");
            }
        }
    }

    /// Clearing the lock hands the free camera the drawn bearing plus any
    /// turn given since (so a drag that breaks the lock turns from what is
    /// on screen), and the side angle eases out.
    #[test]
    fn releasing_the_lock_continues_from_the_drawn_view() {
        let mut view = LockView::default();
        let aim = Aim::between(Vec3::ZERO, Vec3::new(0., 0., -2.));
        assert_eq!(aim.bearing, Some(0.));
        assert_eq!(view.step(0., 1., None, 1.), 1.);
        assert_eq!(view.step(1. / 60., 0., Some(aim), 1.), 0.);
        let (drawn, side, reach) = view.view(0.);
        assert!(
            drawn > 0.5 && drawn < 1.,
            "turning from the free 1.0: {drawn}"
        );
        assert!(side > 0. && side < side_angle(2.) && reach > 0. && reach < 1.);
        // A drag of 0.1 broke the lock between frames.
        view.set_raw(0.);
        let handed = view.step(1. / 60., 0.1, None, 1.);
        assert!((handed - (drawn + 0.1)).abs() < 1e-6);
        assert_eq!(view.view(handed).0, handed);
        for _ in 0..60 {
            view.step(1. / 60., handed, None, 1.);
        }
        assert_eq!(view.view(handed), (handed, 0., 0.));
        // Settings smoothing 0 snaps.
        let mut snap = LockView::default();
        snap.step(1. / 60., 0., Some(aim), 0.);
        assert_eq!(snap.view(0.), (0., aim.side, 1.));
        assert_eq!(locked_distance(2.5, 1.), MIN_DISTANCE);
        assert_eq!(locked_distance(6., 1.), 6.);
        assert_eq!(locked_distance(2., 0.5), 3.);
        // Too close to tell: held.
        assert_eq!(
            Aim::between(Vec3::ZERO, Vec3::new(0.1, 3., 0.)).bearing,
            None
        );
    }

    /// The target cursor glides from the old target to the new one with a
    /// smooth start and stop, the same at every frame rate; a first target
    /// shows at once.
    #[test]
    fn target_cursor_glides_between_targets_at_every_frame_rate() {
        let a = Vec3::new(0., 2., -5.);
        let b = Vec3::new(4., 2., -1.);
        for hz in RATES {
            let mut glide = Glide::default();
            assert_eq!(glide.step(Some((1, a)), 1. / hz), Some(a));
            let mut points = vec![a];
            for _ in 0..(hz * 0.3) as usize {
                points.push(glide.step(Some((2, b)), 1. / hz).unwrap());
            }
            let gap = a.distance(b);
            assert!(points[1].distance(a) < 0.2 * gap, "{hz} fps first step");
            assert_eq!(*points.last().unwrap(), b);
            let steps: Vec<f32> = points
                .windows(2)
                .map(|w| w[1].distance(w[0]) * hz)
                .collect();
            assert!(steps.iter().all(|v| *v < 1.6 * gap / GLIDE), "{hz} fps");
            // Every frame lies on the one smooth path, whatever the rate.
            for (k, p) in points.iter().enumerate() {
                let u = (k as f32 / hz / GLIDE).min(1.);
                let expected = a.lerp(b, u * u * (3. - 2. * u));
                assert!(p.distance(expected) < 1e-4, "{hz} fps frame {k}");
            }
            assert_eq!(glide.step(None, 1. / hz), None);
            assert_eq!(glide.step(Some((2, b)), 1. / hz), Some(b));
        }
    }
}
