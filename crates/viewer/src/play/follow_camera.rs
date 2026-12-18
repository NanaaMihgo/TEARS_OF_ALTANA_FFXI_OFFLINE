//! Stage G1: the third-person play camera after the original client.
//!
//! Presentation only: nothing here feeds the world simulation except the
//! camera yaw the player already steers by. The original runs its camera in
//! ticks of 1/60 s and smooths by repeating a per-tick step once per whole
//! tick; here every per-tick rate is converted to elapsed time so the result
//! is the same at any frame rate:
//! - a "close k of the gap per tick" step covers `1 − (1 − k)^(60·dt)` of it;
//! - a "move v per tick" step moves `v · 60 · dt`.
//!
//! Model: the eye is a world point and the look-at point chases the actor.
//! When the actor moves the eye stays where it was, so the camera is dragged
//! along softly and its bearing follows the actor's path; the horizontal
//! distance then drifts back toward [`TRAIL_DISTANCE`]. Zoom changes the
//! focal value (field of view), not the distance.
//!
//! re728 refinements: the eye's height stays relative to the look-at point
//! (only its horizontal position is dragged, so stairs do not tilt the
//! view); the original's auto-recentre swings the eye behind a player
//! running across the view; wheel zoom eases; a wall pushes the eye in at
//! once and it eases back out; the drawn body turns smoothly while moving.
//! [`Prefs`] carries the Settings > Controls choices (auto-recentre,
//! smoothing, rest field of view); its defaults are the original's.
//!
//! Where the engine differs from the original on purpose: an eye a wall
//! pushed in eases back out to the player's distance (the original keeps
//! the nearer distance until the trail or the player's running restores
//! it, or flies back to a remembered clear position when idle); the
//! "pitch" is held to a band of angles (the original bounds the eye only by
//! floors, ceilings and its height rule).
use glam::{Vec2, Vec3};

/// Gameplay ticks per second.
pub const TICKS_PER_SECOND: f32 = 60.;
/// The original never steps more than this many ticks in one frame.
pub const MAX_FRAME_TICKS: f32 = 20.;
/// Focal value: vertical FOV = 2·atan([`FOCAL_HALF_HEIGHT`] / f).
pub const FOCAL_DEFAULT: f32 = 350.;
pub const FOCAL_MIN: f32 = 242.;
pub const FOCAL_MAX: f32 = 900.;
pub const FOCAL_HALF_HEIGHT: f32 = 192.;
/// Held zoom changes the focal value this much per tick.
pub const ZOOM_PER_TICK: f32 = 6.;
/// One mouse-wheel notch counts as holding a zoom key for this many ticks.
/// (The original binds zoom to held keys; the wheel step is ours.)
pub const WHEEL_TICKS: f32 = 5.;
/// Look-at point height as a fraction of the model height.
pub const LOOK_HEIGHT: f32 = 0.6;
/// The look-at point closes this fraction of its gap per tick.
pub const LOOK_LAG: f32 = 0.25;
/// Beyond this gap the look-at point snaps (travel, respawn).
pub const LOOK_SNAP: f32 = 20.;
/// Yaw per tick at full deflection, before the distance scale.
pub const YAW_PER_TICK: f32 = 0.027_924_4;
/// Free-camera yaw is scaled by this over the current distance.
pub const YAW_REFERENCE_DISTANCE: f32 = 6.;
/// "Pitch" input moves the eye height this much per tick.
pub const HEIGHT_PER_TICK: f32 = 0.106_667;
/// The eye drifts toward this horizontal distance when farther.
pub const TRAIL_DISTANCE: f32 = 6.;
/// Fraction of (d − [`TRAIL_DISTANCE`]) closed per tick.
pub const TRAIL_RATE: f32 = 0.012;
/// Beyond this the eye closes half of the excess at once.
pub const FAR_DISTANCE: f32 = 100.;
/// Minimum horizontal distance; nearer eyes are pushed out.
pub const MIN_DISTANCE: f32 = 3.;
/// Fraction of (3 − d) pushed out per tick.
pub const PUSH_OUT_RATE: f32 = 0.125;
/// Recentre (Home): the eye heads for this far behind the actor ...
pub const RECENTRE_DISTANCE: f32 = 3.;
/// ... closing this fraction per tick ...
pub const RECENTRE_RATE: f32 = 0.125;
/// ... for 8 frames, counted at the original's normal 30 fps cap ...
pub const RECENTRE_SECONDS: f32 = 8. / 30.;
/// ... or until its bearing is within this of behind.
pub const RECENTRE_DONE: f32 = 0.05;
/// A blocked eye sits this far in front of the hit, toward the look-at (the
/// original's free camera moves a blocked eye to 0.5 in front of the hit).
pub const WALL_CLEARANCE: f32 = 0.5;
/// While locked on a target the original keeps a blocked eye 0.2 in front
/// of the hit (its lock framing's own wall rule).
pub const LOCK_WALL_CLEARANCE: f32 = 0.2;
/// The eye keeps this far above floors and below ceilings ...
pub const FLOOR_CLEARANCE: f32 = 0.17;
/// ... probed within this distance of the eye.
pub const FLOOR_PROBE: f32 = 10.;
/// Near plane.
pub const NEAR: f32 = 0.1;

/// re728 auto-recentre (the original's option 0x91): with no camera input,
/// a camera whose view direction meets the player's motion with a dot
/// product inside this band ...
pub const AUTO_RECENTRE_BAND: (f32, f32) = (-0.5, 0.99);
/// ... slides toward behind the player by this fraction of the gap per tick
/// (the original's default speed 50 × 0.01 × 0.05) ...
pub const AUTO_RECENTRE_RATE: f32 = 50. * 0.01 * 0.05;
/// ... once the condition has held for this many ticks (its 4-tick latch) ...
pub const AUTO_RECENTRE_LATCH: f32 = 4.;
/// ... and not within this many ticks of any camera input.
pub const INPUT_HOLD_TICKS: f32 = 10.;
/// re728: an eye pushed in by a wall eases back out by this fraction of the
/// gap per tick (the original's 5 % "fly back"); a push in is immediate.
pub const COLLISION_EASE_OUT: f32 = 0.05;
/// re728: an eye pulled nearer than this to the look-at point by a wall
/// rises by the shortfall, over the player's head (engine-authored).
pub const BODY_CLEARANCE: f32 = 1.2;
/// re728: wheel zoom eases the focal value toward its target by this
/// fraction per tick (the rate the original resets its zoom at).
pub const ZOOM_EASE: f32 = 0.25;
/// re728: the drawn body turns toward the host's facing by this fraction of
/// the angle per tick while moving (engine-authored; the original sets the
/// facing at once and its drawn-model easing is not read). At rest the body
/// shows the host facing exactly.
pub const TURN_EASE: f32 = 0.4;
/// re895: at rest (turning to face a new or engaged target) the drawn body
/// turns by this fraction of the angle per tick: 95 % in about 0.17 s
/// (engine-authored; it used to show the host's facing at once).
pub const REST_TURN_EASE: f32 = 0.25;

/// re880: the look-at point's height follows the actor with a critically
/// damped spring of this smoothing time (seconds), so stairs and step-ups
/// (the host lifts the player 0.33 a step in one tick) become a steady
/// climb on screen; the horizontal follow keeps the original's look lag.
pub const VERTICAL_FOLLOW: f32 = 0.2;
/// re880: ... never trailing the actor's height by more than this (a fall).
pub const VERTICAL_MAX_GAP: f32 = 1.5;
/// re880: a wall coming between the eye and the player pulls the eye in
/// by this fraction of the gap per tick (about 55 ms to 90 %) once it is
/// seen by the side probes ([`ANTICIPATE`]); the wall itself still bounds
/// the eye every frame, so it is never drawn inside geometry.
pub const COLLISION_PUSH_IN: f32 = 0.35;
/// re880: the side probes beside the eye ray sit this far either side of
/// the eye (horizontally), so a pillar or corner sliding toward the ray is
/// met a little before it blocks it.
pub const ANTICIPATE: f32 = 0.35;
/// re880: an orbiting eye's leading probe sits where the orbit takes the
/// eye in this many seconds ...
pub const ORBIT_LEAD: f32 = 0.12;
/// re880: ... at most this far beyond [`ANTICIPATE`].
pub const ORBIT_LEAD_MAX: f32 = 2.;
/// re880: the probe below the eye reaches down to this far above the
/// ground under the eye ...
pub const GROUND_PROBE_MARGIN: f32 = 0.5;
/// re880: ... and at most this far below the eye (ground rising mid-ray,
/// a crest the player runs over, is met before it cuts the ray).
pub const GROUND_PROBE: f32 = 1.5;

/// First person: the camera keys and stick look around without turning the
/// body. The original eases the head-look toward the input times these
/// limits (pitch 81 degrees, yaw 108 degrees) ...
pub const HEAD_LOOK_PITCH: f32 = 1.413_67;
pub const HEAD_LOOK_YAW: f32 = 1.884_9;
/// ... by this fraction of the gap per frame of its normal 30 fps, so the
/// view springs back ahead when they are released.
pub const HEAD_LOOK_EASE: f32 = 0.25;
pub const HEAD_LOOK_FRAMES_PER_SECOND: f32 = 30.;

/// First person: the head-look offsets (x yaw, y pitch; + looks left and
/// up) after `dt` seconds of camera `input` (each axis held to -1..1).
pub fn head_look(look: Vec2, input: Input, dt: f32, prefs: Prefs) -> Vec2 {
    let axis = |v: f32| if v.is_finite() { v.clamp(-1., 1.) } else { 0. };
    let goal = Vec2::new(
        axis(input.yaw) * HEAD_LOOK_YAW,
        axis(input.height) * HEAD_LOOK_PITCH,
    );
    let look = if look.is_finite() { look } else { Vec2::ZERO };
    let frames = if dt.is_finite() {
        (dt.max(0.) * HEAD_LOOK_FRAMES_PER_SECOND).min(MAX_FRAME_TICKS)
    } else {
        0.
    };
    let next = look + (goal - look) * prefs.ease(HEAD_LOOK_EASE, frames);
    if next.distance(goal) < 1e-4 {
        goal
    } else {
        next
    }
}

/// ENGINE-AUTHORED: the most a faster actor quickens the follow
/// ([`Rig::pace`]): the Gameplay page's 2x movement on a mount.
pub const MAX_PACE: f32 = 4.;

/// re880: one critically damped step of `dt` seconds of a value `x` with
/// velocity `v` toward `target`, smoothing time `smooth` (exact for a
/// target held over the step, so any frame rate gives the same path).
pub fn critically_damped(x: f32, v: f32, target: f32, smooth: f32, dt: f32) -> (f32, f32) {
    if !(smooth.is_finite() && smooth > 1e-4) || !x.is_finite() || !v.is_finite() {
        return (target, 0.);
    }
    if !(dt.is_finite() && dt > 0.) {
        return (x, v);
    }
    let w = 2. / smooth;
    let d = x - target;
    let e = (-w * dt).exp();
    let k = v + w * d;
    (target + (d + k * dt) * e, (v - w * k * dt) * e)
}

/// re728 Settings (Controls page) the follow camera reads. The defaults are
/// the original client's behaviour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Prefs {
    /// Swing behind the moving player when there is no camera input.
    pub auto_recentre: bool,
    /// Smoothing time scale: 1 = the original's per-tick rates, 0 = none
    /// (every eased value snaps), 2 = twice as slow.
    pub smoothing: f32,
    /// The rest zoom (focal value) a new camera starts at.
    pub rest_focal: f32,
}
impl Default for Prefs {
    fn default() -> Self {
        Self {
            auto_recentre: true,
            smoothing: 1.,
            rest_focal: FOCAL_DEFAULT,
        }
    }
}
impl Prefs {
    /// Fraction of a gap covered in `ticks` at per-tick `rate`, slowed by
    /// the smoothing scale (0 snaps).
    pub fn ease(&self, rate: f32, ticks: f32) -> f32 {
        if !(self.smoothing.is_finite() && self.smoothing > 1e-3) {
            return 1.;
        }
        approach(rate, ticks / self.smoothing)
    }
}

/// Vertical field of view (radians) for focal value `f`.
pub fn vertical_fov(f: f32) -> f32 {
    2. * (FOCAL_HALF_HEIGHT / f.clamp(FOCAL_MIN, FOCAL_MAX)).atan()
}

/// Ticks represented by `dt` seconds, held to the original's per-frame cap.
pub fn ticks(dt: f32) -> f32 {
    if dt.is_finite() && dt > 0. {
        (dt * TICKS_PER_SECOND).min(MAX_FRAME_TICKS)
    } else {
        0.
    }
}

/// Fraction of a gap covered in `ticks` when each tick closes `rate` of it.
pub fn approach(rate: f32, ticks: f32) -> f32 {
    1. - (1. - rate).powf(ticks.max(0.))
}

/// Focal value after `ticks` of zoom input `axis` (+ narrows the view).
pub fn zoom(focal: f32, axis: f32, ticks: f32) -> f32 {
    let f = if focal.is_finite() {
        focal
    } else {
        FOCAL_DEFAULT
    };
    if !axis.is_finite() || !ticks.is_finite() {
        return f.clamp(FOCAL_MIN, FOCAL_MAX);
    }
    (f + axis * ZOOM_PER_TICK * ticks).clamp(FOCAL_MIN, FOCAL_MAX)
}

/// Free-camera yaw for `ticks` of input `axis` at horizontal distance `d`:
/// the arc speed stays constant whatever the distance.
pub fn yaw_step(axis: f32, ticks: f32, d: f32) -> f32 {
    axis * YAW_PER_TICK * ticks * (YAW_REFERENCE_DISTANCE / d.max(0.1))
}

/// Horizontal distance after `ticks` of the free-camera distance rules.
pub fn trail(d: f32, ticks: f32) -> f32 {
    let mut d = d;
    if d > FAR_DISTANCE {
        d -= 0.5 * (d - FAR_DISTANCE);
    }
    if d > TRAIL_DISTANCE {
        d -= (d - TRAIL_DISTANCE) * approach(TRAIL_RATE, ticks);
    } else if d < MIN_DISTANCE {
        d += (MIN_DISTANCE - d) * approach(PUSH_OUT_RATE, ticks);
    }
    d
}

/// An angle wrapped into [-π, π).
pub fn wrap(a: f32) -> f32 {
    let a = (a + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU);
    a - std::f32::consts::PI
}

/// Presentation-only camera state kept beside the saved yaw/pitch/distance.
#[derive(Clone, Debug, PartialEq)]
pub struct Rig {
    /// Smoothed look-at point; `None` snaps to the actor on the next use.
    pub look: Option<Vec3>,
    /// The focal value drawn now ...
    pub focal: f32,
    /// ... and the one wheel zoom eases it toward (re728).
    pub focal_target: f32,
    /// Seconds of recentring left.
    pub recentre: Option<f32>,
    /// re728: ticks since the last camera input (auto-recentre waits for
    /// [`INPUT_HOLD_TICKS`]).
    pub idle_ticks: f32,
    /// re728: ticks the auto-recentre condition has held.
    pub latch_ticks: f32,
    /// re728: how far along its ray the eye may sit after wall collision,
    /// eased back out; `None` snaps on the next use.
    pub clear: Option<f32>,
    /// re728: the drawn body's facing (shown while moving; at rest it is
    /// the host's, so a move from rest turns from there).
    pub heading: Option<f32>,
    /// re880: the look-at point's vertical velocity ([`VERTICAL_FOLLOW`]).
    pub look_vy: f32,
    /// ENGINE-AUTHORED: the moving actor's speed over the original's run
    /// (the Gameplay page's movement speed; 1 at rest and by default).
    /// The follow rates are the original's, tuned to its one run speed: at
    /// twice that speed the eye trailed out to its farthest and the height
    /// spring to its limit, where each rides stiffly and shows every step.
    /// A faster actor therefore runs the follow's clock faster by the same
    /// factor (the look lag, the trail, the swing behind, the height
    /// spring and the push in from a wall), so over a metre run the
    /// camera does what it does at the original's speed. Set before a
    /// step; never slower than 1.
    pub pace: f32,
}
impl Default for Rig {
    fn default() -> Self {
        Self {
            look: None,
            focal: FOCAL_DEFAULT,
            focal_target: FOCAL_DEFAULT,
            recentre: None,
            idle_ticks: INPUT_HOLD_TICKS,
            latch_ticks: 0.,
            clear: None,
            heading: None,
            look_vy: 0.,
            pace: 1.,
        }
    }
}

/// One camera tick's inputs.
#[derive(Clone, Copy, Debug, Default)]
pub struct Input {
    /// Yaw axis: + orbits the eye toward +yaw (our Left arrow).
    pub yaw: f32,
    /// Height axis: + raises the eye (our Up arrow).
    pub height: f32,
}

/// What the camera knows of the player this tick.
#[derive(Clone, Copy, Debug, Default)]
pub struct Actor {
    /// Where the look-at point should be.
    pub look_target: Vec3,
    /// Facing (forward = sin, cos).
    pub heading: f32,
    /// Eye height above the look-at point a recentre aims for.
    pub head: f32,
    /// Horizontal motion direction (x, z) this tick, zero when standing.
    pub motion: Vec2,
}

impl Rig {
    /// A rig starting at the given preferences' rest zoom.
    #[cfg(test)]
    pub fn with_prefs(prefs: Prefs) -> Self {
        let focal = zoom(prefs.rest_focal, 0., 0.);
        Self {
            focal,
            focal_target: focal,
            ..Self::default()
        }
    }
    /// The follow's clock rate ([`Rig::pace`], held to 1..[`MAX_PACE`]).
    pub fn follow_rate(&self) -> f32 {
        if self.pace.is_finite() {
            self.pace.clamp(1., MAX_PACE)
        } else {
            1.
        }
    }
    /// Wheel zoom: the target moves at once, the drawn value eases.
    pub fn zoom(&mut self, amount: f32) {
        self.focal_target = zoom(self.focal_target, amount, WHEEL_TICKS);
    }
    /// Advance the rig by `dt` with the original's rules and default
    /// preferences. `offset` is the eye relative to the previous look-at
    /// point. Returns the eye relative to the new look-at point.
    #[cfg(test)]
    pub fn step(&mut self, dt: f32, offset: Vec3, actor: Actor, input: Input) -> Vec3 {
        self.step_with(dt, offset, actor, input, Prefs::default())
    }
    /// [`Rig::step`] with the re728 Settings.
    pub fn step_with(
        &mut self,
        dt: f32,
        offset: Vec3,
        actor: Actor,
        input: Input,
        prefs: Prefs,
    ) -> Vec3 {
        let n = ticks(dt);
        // The follow's own ticks: more of them for a faster actor.
        let pace = self.follow_rate();
        let follow = n * pace;
        let look_target = actor.look_target;
        if !look_target.is_finite() {
            return offset;
        }
        if !self.focal_target.is_finite() {
            self.focal_target = FOCAL_DEFAULT;
        }
        self.focal_target = self.focal_target.clamp(FOCAL_MIN, FOCAL_MAX);
        let f = if self.focal.is_finite() {
            self.focal
        } else {
            self.focal_target
        };
        self.focal = f + (self.focal_target - f) * prefs.ease(ZOOM_EASE, n);
        if (self.focal - self.focal_target).abs() < 0.01 {
            self.focal = self.focal_target;
        }
        let kept = self
            .look
            .filter(|l| l.is_finite() && l.distance(look_target) < LOOK_SNAP);
        if kept.is_none() {
            // Travel or respawn: collision and the drawn facing start over.
            self.clear = None;
            self.heading = None;
            self.look_vy = 0.;
        }
        let previous = kept.unwrap_or(look_target);
        let mut look = previous + (look_target - previous) * prefs.ease(LOOK_LAG, follow);
        // re880: the height follows on its own spring (stairs, step-ups).
        let (y, vy) = critically_damped(
            previous.y,
            self.look_vy,
            look_target.y,
            VERTICAL_FOLLOW * prefs.smoothing.max(0.) / pace,
            dt.clamp(0., MAX_FRAME_TICKS / TICKS_PER_SECOND),
        );
        look.y = y.clamp(
            look_target.y - VERTICAL_MAX_GAP,
            look_target.y + VERTICAL_MAX_GAP,
        );
        self.look_vy = if look.y == y { vy } else { 0. };
        self.look = Some(look);
        if !offset.is_finite() {
            return offset;
        }
        // The eye stays put horizontally while the look-at point moves, so
        // the camera is dragged along; its height keeps to the look-at
        // point (re728: stairs and slopes no longer tilt the view).
        let moved = previous + offset - look;
        let mut rel = Vec3::new(moved.x, offset.y, moved.z);
        let mut d = Vec2::new(rel.x, rel.z).length();
        let mut bearing = if d > 1e-4 { rel.x.atan2(rel.z) } else { 0. };
        let mut active = false;
        if input.yaw.is_finite() && input.yaw != 0. {
            bearing += yaw_step(input.yaw, n, d);
            self.recentre = None;
            active = true;
        }
        if input.height.is_finite() && input.height != 0. {
            rel.y += input.height * HEIGHT_PER_TICK * n;
            self.recentre = None;
            active = true;
        }
        if active {
            self.input_seen();
        } else {
            self.idle_ticks = (self.idle_ticks + n).min(1e6);
        }
        if let Some(left) = self.recentre {
            let behind = actor.heading + std::f32::consts::PI;
            let target = Vec3::new(
                behind.sin() * RECENTRE_DISTANCE,
                actor.head,
                behind.cos() * RECENTRE_DISTANCE,
            );
            let k = approach(RECENTRE_RATE, n);
            let flat_rel = Vec3::new(bearing.sin() * d, rel.y, bearing.cos() * d);
            rel = flat_rel + (target - flat_rel) * k;
            d = Vec2::new(rel.x, rel.z).length();
            bearing = if d > 1e-4 { rel.x.atan2(rel.z) } else { behind };
            let left = left - dt.max(0.);
            self.recentre =
                (left > 1e-4 && wrap(bearing - behind).abs() >= RECENTRE_DONE).then_some(left);
        } else {
            if prefs.auto_recentre {
                bearing = self.auto_recentre(bearing, d, actor.motion, follow);
            } else {
                self.latch_ticks = 0.;
            }
            d = trail(d, follow);
        }
        Vec3::new(bearing.sin() * d, rel.y, bearing.cos() * d)
    }
    /// Camera input seen outside [`Rig::step`] (mouse drag): auto-recentre
    /// waits again.
    pub fn input_seen(&mut self) {
        self.idle_ticks = 0.;
        self.latch_ticks = 0.;
    }
    /// The original's auto-recentre: with no recent camera input, a camera
    /// looking across (not along, not against) the player's motion swings
    /// toward behind it. Running toward the camera never turns it.
    fn auto_recentre(&mut self, bearing: f32, d: f32, motion: Vec2, n: f32) -> f32 {
        let m = motion.normalize_or_zero();
        if m == Vec2::ZERO || d < 1e-3 || self.idle_ticks < INPUT_HOLD_TICKS {
            self.latch_ticks = 0.;
            return bearing;
        }
        // The view direction (eye toward look-at) on the ground plane.
        let view = -Vec2::new(bearing.sin(), bearing.cos());
        let dot = view.dot(m);
        if !(dot > AUTO_RECENTRE_BAND.0 && dot < AUTO_RECENTRE_BAND.1) {
            self.latch_ticks = 0.;
            return bearing;
        }
        self.latch_ticks += n;
        if self.latch_ticks < AUTO_RECENTRE_LATCH {
            return bearing;
        }
        let behind = (-m.x).atan2(-m.y);
        bearing + wrap(behind - bearing) * approach(AUTO_RECENTRE_RATE, n)
    }
    /// re728: ease the wall-collision distance. `hit` is how far along the
    /// ray the eye may sit now (the full distance when nothing blocks);
    /// re880: `soft` is the nearest the side probes allow ([`ANTICIPATE`]).
    /// The eye eases in toward the nearer of the two at
    /// [`COLLISION_PUSH_IN`] and back out at [`COLLISION_EASE_OUT`] (both
    /// scaled by the smoothing), and never sits beyond `hit`.
    pub fn ease_clear(&mut self, hit: f32, soft: f32, dt: f32, prefs: Prefs) -> f32 {
        if !hit.is_finite() {
            return self.clear.unwrap_or(0.);
        }
        let target = if soft.is_finite() { soft.min(hit) } else { hit };
        let next = match self.clear.filter(|c| c.is_finite()) {
            Some(c) if target > c => c + (target - c) * prefs.ease(COLLISION_EASE_OUT, ticks(dt)),
            // A faster actor meets the wall sooner: the push in keeps pace.
            Some(c) => {
                c + (target - c) * prefs.ease(COLLISION_PUSH_IN, ticks(dt) * self.follow_rate())
            }
            None => target,
        };
        let next = if (target - next).abs() < 1e-3 {
            target
        } else {
            next
        }
        .min(hit);
        self.clear = Some(next);
        next
    }
    /// re728: ease the drawn facing toward the host's while `moving`;
    /// re895: and at rest, at [`REST_TURN_EASE`] (a turn to face a target).
    pub fn ease_heading(&mut self, host: f32, moving: bool, dt: f32, prefs: Prefs) -> f32 {
        if !host.is_finite() {
            self.heading = None;
            return host;
        }
        let rate = if moving { TURN_EASE } else { REST_TURN_EASE };
        let next = match self.heading.filter(|h| h.is_finite()) {
            Some(h) => {
                let h = h + wrap(host - h) * prefs.ease(rate, ticks(dt));
                if wrap(host - h).abs() < 1e-3 {
                    host
                } else {
                    wrap(h)
                }
            }
            None => host,
        };
        self.heading = Some(next);
        next
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(look: Vec3) -> Actor {
        Actor {
            look_target: look,
            heading: 0.,
            head: 0.8,
            motion: Vec2::ZERO,
        }
    }

    #[test]
    fn focal_value_gives_the_original_field_of_view_and_zoom_band() {
        assert!((vertical_fov(FOCAL_DEFAULT).to_degrees() - 57.48).abs() < 0.05);
        assert!((vertical_fov(FOCAL_MIN).to_degrees() - 76.8).abs() < 0.1);
        assert!((vertical_fov(FOCAL_MAX).to_degrees() - 24.1).abs() < 0.1);
        assert!((vertical_fov(280.).to_degrees() - 68.9).abs() < 0.1);
        // 6 per tick: one second of held zoom moves f by 360, then clamps.
        assert_eq!(zoom(350., 1., 60.), 710.);
        assert_eq!(zoom(350., 1., 120.), FOCAL_MAX);
        assert_eq!(zoom(350., -1., 60.), FOCAL_MIN);
        assert_eq!(zoom(f32::NAN, 1., 0.), FOCAL_DEFAULT);
        assert_eq!(zoom(350., f32::NAN, 1.), 350.);
    }

    #[test]
    fn per_tick_rates_are_frame_rate_independent() {
        assert_eq!(ticks(1. / 60.), 1.);
        assert_eq!(ticks(1.), MAX_FRAME_TICKS);
        assert_eq!(ticks(f32::NAN), 0.);
        assert_eq!(ticks(-1.), 0.);
        // Two half steps equal one whole step.
        let whole = approach(LOOK_LAG, 2.);
        let half = approach(LOOK_LAG, 1.);
        assert!((1. - (1. - half) * (1. - half) - whole).abs() < 1e-6);
        assert!((approach(LOOK_LAG, 1.) - 0.25).abs() < 1e-6);
        // Trailing distance: 60 Hz, 30 Hz and 144 Hz agree after one second.
        let run = |hz: f32| {
            let mut d = 20.;
            for _ in 0..hz as usize {
                d = trail(d, ticks(1. / hz));
            }
            d
        };
        let expected = 6. + 14. * 0.988f32.powi(60);
        for hz in [30., 60., 144.] {
            assert!((run(hz) - expected).abs() < 1e-3, "{hz} Hz: {}", run(hz));
        }
        // Yaw: 1.6°/tick at the 6-unit reference distance, faster nearer.
        assert!((yaw_step(1., 60., 6.) - 1.675_464).abs() < 1e-4);
        assert!((yaw_step(1., 60., 3.) - 2. * 1.675_464).abs() < 1e-3);
    }

    #[test]
    fn distance_rules_trail_to_six_and_push_out_below_three() {
        assert_eq!(trail(4.5, 10.), 4.5);
        assert!((trail(10., 1.) - (10. - 4. * 0.012)).abs() < 1e-5);
        assert!((trail(2., 1.) - 2.125).abs() < 1e-5);
        assert!(trail(2., 600.) > 2.999 && trail(2., 600.) <= 3.);
        assert!(trail(10., 6000.) - 6. < 1e-3);
        // Far eyes first close half the excess at once.
        assert!(trail(300., 0.) == 200.);
    }

    #[test]
    fn rig_drags_the_eye_and_lags_the_look_at_point() {
        let mut rig = Rig::default();
        let offset = Vec3::new(0., 1., 6.);
        // First use snaps to the actor.
        let out = rig.step(1. / 60., offset, at(Vec3::ZERO), Input::default());
        assert_eq!(rig.look, Some(Vec3::ZERO));
        assert!((out - offset).length() < 1e-5);
        // The actor steps sideways: the look-at point covers a quarter
        // per tick and the eye stays in the world, so the bearing turns.
        let out = rig.step(
            1. / 60.,
            offset,
            at(Vec3::new(1., 0., 0.)),
            Input::default(),
        );
        assert!((rig.look.unwrap().x - 0.25).abs() < 1e-5);
        assert!(out.x < -0.2 && out.y == 1.);
        // Far teleports snap.
        rig.step(1. / 60., offset, at(Vec3::splat(100.)), Input::default());
        assert_eq!(rig.look, Some(Vec3::splat(100.)));
        // Same drag at 30 Hz and 120 Hz over a quarter second (approx).
        let drag = |hz: f32| {
            let mut rig = Rig::default();
            let mut off = offset;
            rig.step(0., off, at(Vec3::ZERO), Input::default());
            for i in 1..=(hz / 4.) as usize {
                let t = i as f32 / hz;
                off = rig.step(
                    1. / hz,
                    off,
                    at(Vec3::new(4. * t, 0., 0.)),
                    Input::default(),
                );
            }
            (rig.look.unwrap(), off)
        };
        let (l30, o30) = drag(30.);
        let (l120, o120) = drag(120.);
        assert!(l30.distance(l120) < 0.05 && o30.distance(o120) < 0.05);
    }

    #[test]
    fn rig_input_and_recentre() {
        let mut rig = Rig::default();
        let offset = Vec3::new(6., 1., 0.); // bearing +90°
        rig.step(0., offset, at(Vec3::ZERO), Input::default());
        let out = rig.step(
            1. / 60.,
            offset,
            at(Vec3::ZERO),
            Input {
                yaw: 1.,
                height: 1.,
            },
        );
        let bearing = out.x.atan2(out.z);
        assert!((bearing - (std::f32::consts::FRAC_PI_2 + YAW_PER_TICK)).abs() < 1e-5);
        assert!((out.y - (1. + HEIGHT_PER_TICK)).abs() < 1e-5);
        // Home: the eye heads for 3 behind the actor (facing +Z → eye at −Z).
        rig.recentre = Some(RECENTRE_SECONDS);
        let mut off = out;
        for _ in 0..16 {
            off = rig.step(1. / 60., off, at(Vec3::ZERO), Input::default());
        }
        assert!(rig.recentre.is_none());
        // 16 ticks at 12.5 % cover 88 % of the way.
        assert!(off.z < -1.5, "{off:?}");
        // Input cancels a recentre.
        rig.recentre = Some(RECENTRE_SECONDS);
        rig.step(
            1. / 60.,
            off,
            at(Vec3::ZERO),
            Input {
                yaw: -1.,
                height: 0.,
            },
        );
        assert!(rig.recentre.is_none());
        // Already behind: stops at once.
        rig.recentre = Some(RECENTRE_SECONDS);
        rig.step(
            1. / 60.,
            Vec3::new(0., 0.8, -3.),
            at(Vec3::ZERO),
            Input::default(),
        );
        assert!(rig.recentre.is_none());
    }

    #[test]
    fn eye_height_follows_the_look_at_point_up_stairs() {
        // re728: climbing 5 units (a long stair) keeps the eye's height above
        // the look-at point; only the horizontal position is dragged.
        let mut rig = Rig::default();
        let mut off = Vec3::new(0., 1.2, 6.);
        rig.step(0., off, at(Vec3::ZERO), Input::default());
        for i in 1..=120 {
            let t = i as f32 / 60.;
            off = rig.step(
                1. / 60.,
                off,
                at(Vec3::new(0., 2.5 * t, -2.5 * t)),
                Input::default(),
            );
        }
        assert!((off.y - 1.2).abs() < 1e-4, "{off:?}");
    }

    fn mover(look: Vec3, motion: Vec2) -> Actor {
        Actor {
            look_target: look,
            heading: motion.x.atan2(motion.y),
            head: 0.8,
            motion,
        }
    }

    #[test]
    fn auto_recentre_swings_behind_a_crossing_runner_but_not_toward_the_camera() {
        let prefs = Prefs::default();
        // Eye east of the player (bearing +90°), player runs north (+Z):
        // the view crosses the motion, so the eye swings to the south.
        let mut rig = Rig::default();
        let mut off = Vec3::new(6., 1., 0.);
        rig.step_with(0., off, mover(Vec3::ZERO, Vec2::Y), Input::default(), prefs);
        let mut p = Vec3::ZERO;
        for _ in 0..240 {
            p.z += 5. / 60.;
            off = rig.step_with(1. / 60., off, mover(p, Vec2::Y), Input::default(), prefs);
        }
        let bearing = off.x.atan2(off.z);
        assert!(
            wrap(bearing - std::f32::consts::PI).abs() < 0.35,
            "{bearing}"
        );
        // Off: the same run only drags the eye along.
        let mut plain = Rig::default();
        let mut off2 = Vec3::new(6., 1., 0.);
        let off_prefs = Prefs {
            auto_recentre: false,
            ..prefs
        };
        plain.step_with(
            0.,
            off2,
            mover(Vec3::ZERO, Vec2::Y),
            Input::default(),
            off_prefs,
        );
        let mut p = Vec3::ZERO;
        for _ in 0..240 {
            p.z += 5. / 60.;
            off2 = plain.step_with(
                1. / 60.,
                off2,
                mover(p, Vec2::Y),
                Input::default(),
                off_prefs,
            );
        }
        let plain_bearing = off2.x.atan2(off2.z);
        assert!(
            wrap(plain_bearing - std::f32::consts::PI).abs()
                > wrap(bearing - std::f32::consts::PI).abs() + 0.1
        );
        // Running straight at the camera (dot −1) never turns it.
        let mut toward = Rig::default();
        let off3 = Vec3::new(0., 1., 6.);
        toward.step_with(
            0.,
            off3,
            mover(Vec3::ZERO, Vec2::Y),
            Input::default(),
            prefs,
        );
        let out = toward.step_with(
            1. / 60.,
            off3,
            mover(Vec3::new(0., 0., 0.05), Vec2::Y),
            Input::default(),
            prefs,
        );
        assert!(out.x.abs() < 1e-4, "{out:?}");
        // Camera input holds it off for 10 ticks.
        let mut held = Rig::default();
        held.step_with(0., off, mover(Vec3::ZERO, Vec2::Y), Input::default(), prefs);
        held.input_seen();
        held.step_with(
            1. / 60.,
            Vec3::new(6., 1., 0.),
            mover(Vec3::ZERO, Vec2::Y),
            Input::default(),
            prefs,
        );
        assert_eq!(held.latch_ticks, 0.);
    }

    #[test]
    fn wheel_zoom_eases_and_smoothing_scales_every_ease() {
        let mut rig = Rig::default();
        rig.zoom(1.);
        assert_eq!(rig.focal_target, 350. + 30.);
        assert_eq!(rig.focal, 350.);
        rig.step(
            1. / 60.,
            Vec3::new(0., 1., 6.),
            at(Vec3::ZERO),
            Input::default(),
        );
        assert!((rig.focal - (350. + 30. * 0.25)).abs() < 1e-3);
        for _ in 0..60 {
            rig.step(
                1. / 60.,
                Vec3::new(0., 1., 6.),
                at(Vec3::ZERO),
                Input::default(),
            );
        }
        assert_eq!(rig.focal, 380.);
        // Smoothing 0 snaps; 2 halves the per-tick ease.
        let off = Prefs {
            smoothing: 0.,
            ..Prefs::default()
        };
        assert_eq!(off.ease(LOOK_LAG, 1.), 1.);
        let slow = Prefs {
            smoothing: 2.,
            ..Prefs::default()
        };
        assert!((slow.ease(LOOK_LAG, 2.) - 0.25).abs() < 1e-6);
        assert_eq!(Prefs::default().ease(LOOK_LAG, 1.), approach(LOOK_LAG, 1.));
        // The rest zoom from the field-of-view setting.
        let wide = Rig::with_prefs(Prefs {
            rest_focal: 280.,
            ..Prefs::default()
        });
        assert_eq!((wide.focal, wide.focal_target), (280., 280.));
    }

    #[test]
    fn collision_bounds_the_eye_eases_in_when_anticipated_and_out_slowly() {
        let prefs = Prefs::default();
        let mut rig = Rig::default();
        assert_eq!(rig.ease_clear(6., 6., 1. / 60., prefs), 6.);
        // A wall on the ray at 2: the eye is never beyond it.
        assert_eq!(rig.ease_clear(2., 2., 1. / 60., prefs), 2.);
        // Clear again: 5 % of the gap per tick.
        let next = rig.ease_clear(6., 6., 1. / 60., prefs);
        assert!((next - (2. + 4. * 0.05)).abs() < 1e-4, "{next}");
        // re880: a pillar the side probes meet at 2 while the ray is still
        // clear: the eye eases in (35 % per tick), it does not jump.
        let mut rig = Rig::default();
        rig.ease_clear(6., 6., 1. / 60., prefs);
        let c = rig.ease_clear(6., 2., 1. / 60., prefs);
        assert!((c - (6. - 4. * COLLISION_PUSH_IN)).abs() < 1e-4, "{c}");
        // Six ticks later it is within 10 % of the probe's distance.
        let mut c = c;
        for _ in 0..5 {
            c = rig.ease_clear(6., 2., 1. / 60., prefs);
        }
        assert!(c < 2.4, "{c}");
        // The ray itself blocked nearer than the eased eye: bounded at once.
        assert_eq!(rig.ease_clear(1.5, 1.5, 1. / 60., prefs), 1.5);
        // In and out at 30, 60 and 144 Hz agree.
        let run = |hz: f32, soft: f32| {
            let mut rig = Rig::default();
            rig.ease_clear(6., 6., 0., prefs);
            rig.ease_clear(2., 2., 0., prefs);
            let mut c = 0.;
            for _ in 0..hz as usize / 2 {
                c = rig.ease_clear(6., soft, 1. / hz, prefs);
            }
            c
        };
        for soft in [6., 2.5] {
            for hz in [30., 144.] {
                let (a, b) = (run(hz, soft), run(60., soft));
                assert!((a - b).abs() < 1e-3, "{hz} Hz soft {soft}: {a} vs {b}");
            }
        }
        let pin = |hz: f32| {
            let mut rig = Rig::default();
            rig.ease_clear(6., 6., 0., prefs);
            let mut c = 0.;
            for _ in 0..hz as usize / 10 {
                c = rig.ease_clear(6., 2., 1. / hz, prefs);
            }
            c
        };
        assert!((pin(30.) - pin(120.)).abs() < 1e-3);
        assert!(rig.ease_clear(f32::NAN, 1., 1. / 60., prefs).is_finite());
        // Without a usable side probe the ray alone decides.
        let mut plain = Rig::default();
        assert_eq!(plain.ease_clear(3., f32::NAN, 1. / 60., prefs), 3.);
    }

    #[test]
    fn critically_damped_follow_is_frame_rate_independent_and_settles() {
        // A held target: 30, 60, 120 and 240 Hz trace the same path.
        let path = |hz: f32| {
            let (mut x, mut v) = (0., 0.);
            let mut at = Vec::new();
            for i in 1..=(hz as usize) {
                (x, v) = critically_damped(x, v, 1., VERTICAL_FOLLOW, 1. / hz);
                if i % (hz as usize / 10) == 0 {
                    at.push(x);
                }
            }
            at
        };
        let base = path(60.);
        for hz in [30., 120., 240.] {
            for (a, b) in path(hz).iter().zip(&base) {
                assert!((a - b).abs() < 1e-4, "{hz} Hz {a} vs {b}");
            }
        }
        // No overshoot and settled after a second.
        assert!(base.iter().all(|x| *x <= 1. + 1e-6));
        assert!((base.last().unwrap() - 1.).abs() < 1e-3);
        // A staircase (0.33 every 4 ticks) becomes a steady climb: the
        // per-tick rise varies far less than the steps' 0.33.
        let (mut x, mut v) = (0., 0.);
        let mut rises = Vec::new();
        for i in 0..240 {
            let target = 0.33 * (i / 4) as f32;
            let before = x;
            (x, v) = critically_damped(x, v, target, VERTICAL_FOLLOW, 1. / 60.);
            if i > 60 {
                rises.push(x - before);
            }
        }
        let lo = rises.iter().cloned().fold(f32::MAX, f32::min);
        let hi = rises.iter().cloned().fold(f32::MIN, f32::max);
        assert!(hi - lo < 0.04, "{lo}..{hi}");
        // Smoothing 0 snaps; bad input snaps to the target.
        assert_eq!(critically_damped(0., 0., 2., 0., 1. / 60.), (2., 0.));
        assert_eq!(critically_damped(f32::NAN, 0., 2., 0.2, 1. / 60.), (2., 0.));
        assert_eq!(critically_damped(1., 0.5, 2., 0.2, 0.), (1., 0.5));
    }

    #[test]
    fn the_look_at_height_climbs_stairs_smoothly_and_never_trails_far() {
        let mut rig = Rig::default();
        let off = Vec3::new(0., 1.2, 6.);
        rig.step(0., off, at(Vec3::ZERO), Input::default());
        // Steps of 0.33 every 4 ticks while running 5 units/s.
        let mut ys = Vec::new();
        for i in 1..=120 {
            let step = 0.33 * (i / 4) as f32;
            rig.step(
                1. / 60.,
                off,
                at(Vec3::new(0., step, -5. * i as f32 / 60.)),
                Input::default(),
            );
            ys.push(rig.look.unwrap().y);
        }
        let rises: Vec<f32> = ys.windows(2).skip(40).map(|w| w[1] - w[0]).collect();
        let lo = rises.iter().cloned().fold(f32::MAX, f32::min);
        let hi = rises.iter().cloned().fold(f32::MIN, f32::max);
        assert!(lo >= 0. && hi - lo < 0.04, "{lo}..{hi}");
        // A long fall: the look-at point keeps within 1.5 of the actor.
        let mut y = 10.;
        rig.step(0., off, at(Vec3::new(0., y, 0.)), Input::default());
        for _ in 0..30 {
            y -= 1.;
            rig.step(1. / 60., off, at(Vec3::new(0., y, 0.)), Input::default());
            assert!((rig.look.unwrap().y - y).abs() <= VERTICAL_MAX_GAP + 1e-4);
        }
    }

    /// A run of `seconds` at `speed` units/s along -z (up 45-degree stairs
    /// when `stairs`: 0.33 a step) with the follow at `pace`: the eye's
    /// horizontal distance, the look-at point's lag behind the actor, and
    /// the spread of its rise per tick over the last second.
    fn paced_run(speed: f32, pace: f32, stairs: bool, seconds: f32) -> (f32, f32, f32) {
        let mut rig = Rig {
            pace,
            ..Rig::default()
        };
        let mut off = Vec3::new(0., 1.2, 6.);
        rig.step(0., off, at(Vec3::ZERO), Input::default());
        let n = (seconds * 60.) as usize;
        let (mut ys, mut lag) = (Vec::new(), 0.);
        for i in 1..=n {
            let run = speed * i as f32 / 60.;
            let y = if stairs {
                0.33 * (run / 0.33).floor()
            } else {
                0.
            };
            let actor = Vec3::new(0., y, -run);
            off = rig.step(
                1. / 60.,
                off,
                mover(actor, Vec2::new(0., -1.)),
                Input::default(),
            );
            let look = rig.look.unwrap();
            ys.push(look.y);
            lag = Vec2::new(look.x - actor.x, look.z - actor.z).length();
        }
        let rises: Vec<f32> = ys.windows(2).skip(n - 61).map(|w| w[1] - w[0]).collect();
        let lo = rises.iter().cloned().fold(f32::MAX, f32::min);
        let hi = rises.iter().cloned().fold(f32::MIN, f32::max);
        (Vec2::new(off.x, off.z).length(), lag, hi - lo)
    }
    /// The follow keeps pace with a faster actor: at twice the original's
    /// run the eye trails and the look-at point lags as they do at the
    /// original's speed, and the height still climbs stairs steadily. At
    /// the original's rates the eye trails far out and the height spring
    /// rides its limit, passing every stair to the view.
    #[test]
    fn a_faster_actor_is_followed_as_the_original_run_is() {
        let (trail, lag, _) = paced_run(5., 1., false, 20.);
        let (paced_trail, paced_lag, _) = paced_run(10., 2., false, 20.);
        let (far_trail, far_lag, _) = paced_run(10., 1., false, 20.);
        assert!((trail - 12.9).abs() < 0.3, "{trail}");
        assert!(
            (paced_trail - trail).abs() < 0.3,
            "{paced_trail} vs {trail}"
        );
        assert!(far_trail > trail + 5., "{far_trail}");
        assert!((lag - 0.25).abs() < 0.01, "{lag}");
        assert!(paced_lag <= lag && paced_lag > 0.8 * lag, "{paced_lag}");
        assert!((far_lag - 2. * lag).abs() < 0.02, "{far_lag}");
        // Stairs: steady at the original's speed, and at twice it with the
        // follow keeping pace; stiff at twice it without.
        let (_, _, steady) = paced_run(5., 1., true, 4.);
        let (_, _, paced) = paced_run(10., 2., true, 4.);
        let (_, _, stiff) = paced_run(10., 1., true, 4.);
        assert!(steady < 0.04, "{steady}");
        assert!(paced < 0.08, "{paced}");
        assert!(stiff > 0.3, "{stiff}");
        // Never slower than the original, and bounded.
        for (pace, rate) in [(0.5, 1.), (f32::NAN, 1.), (1.5, 1.5), (99., MAX_PACE)] {
            let rig = Rig {
                pace,
                ..Rig::default()
            };
            assert_eq!(rig.follow_rate(), rate);
        }
        // The push in from a wall keeps pace too.
        let pushed = |pace: f32| {
            let mut rig = Rig {
                pace,
                ..Rig::default()
            };
            rig.ease_clear(10., 10., 1. / 60., Prefs::default());
            rig.ease_clear(10., 4., 1. / 60., Prefs::default())
        };
        assert!((pushed(1.) - (10. - 6. * COLLISION_PUSH_IN)).abs() < 1e-4);
        assert!(pushed(2.) < pushed(1.) - 1.);
    }

    #[test]
    fn first_person_head_look_eases_to_the_original_limits_and_springs_back() {
        let prefs = Prefs::default();
        let left_up = Input {
            yaw: 1.,
            height: 1.,
        };
        // One original frame (1/30 s) covers a quarter of the way.
        let one = head_look(Vec2::ZERO, left_up, 1. / 30., prefs);
        assert!((one.x - 0.25 * HEAD_LOOK_YAW).abs() < 1e-4, "{one}");
        assert!((one.y - 0.25 * HEAD_LOOK_PITCH).abs() < 1e-4, "{one}");
        // Held: it settles on 108 and 81 degrees, never beyond, even when
        // a fast camera-speed setting sends more than full deflection.
        let mut look = Vec2::ZERO;
        for _ in 0..120 {
            look = head_look(
                look,
                Input {
                    yaw: 3.,
                    height: -3.,
                },
                1. / 60.,
                prefs,
            );
        }
        assert_eq!(look, Vec2::new(HEAD_LOOK_YAW, -HEAD_LOOK_PITCH));
        assert!((HEAD_LOOK_YAW.to_degrees() - 108.).abs() < 0.1);
        assert!((HEAD_LOOK_PITCH.to_degrees() - 81.).abs() < 0.1);
        // Released: back to straight ahead.
        for _ in 0..120 {
            look = head_look(look, Input::default(), 1. / 60., prefs);
        }
        assert_eq!(look, Vec2::ZERO);
        // Frame-rate independent; bad input is ignored.
        let run = |hz: f32| {
            let mut l = Vec2::ZERO;
            for _ in 0..(hz / 5.) as usize {
                l = head_look(l, left_up, 1. / hz, prefs);
            }
            l
        };
        assert!(run(30.).distance(run(120.)) < 1e-3);
        let bad = Input {
            yaw: f32::NAN,
            height: f32::INFINITY,
        };
        assert!(head_look(Vec2::NAN, bad, f32::NAN, prefs).is_finite());
    }

    #[test]
    fn drawn_facing_turns_smoothly_while_moving_and_at_rest() {
        let prefs = Prefs::default();
        let mut rig = Rig::default();
        assert_eq!(rig.ease_heading(0., true, 1. / 60., prefs), 0.);
        // A reversal turns over a few ticks, not at once.
        let h = rig.ease_heading(std::f32::consts::PI, true, 1. / 60., prefs);
        assert!(h.abs() > 1.0 && h.abs() < 1.5, "{h}");
        let mut h = h;
        for _ in 0..30 {
            h = rig.ease_heading(std::f32::consts::PI, true, 1. / 60., prefs);
        }
        assert!(wrap(h - std::f32::consts::PI).abs() < 1e-3);
        // re895: standing still, a turn to face a target eases too, quickly
        // (95 % by 0.17 s), and settles on the host's facing exactly.
        for _ in 0..60 {
            rig.ease_heading(0., true, 1. / 60., prefs);
        }
        assert_eq!(rig.heading, Some(0.));
        let first = rig.ease_heading(1.25, false, 1. / 60., prefs);
        assert!((first - 1.25 * REST_TURN_EASE).abs() < 1e-4, "{first}");
        let mut h = first;
        for _ in 0..9 {
            h = rig.ease_heading(1.25, false, 1. / 60., prefs);
        }
        assert!((1.25 - h) < 0.06 * 1.25, "{h}");
        for _ in 0..30 {
            rig.ease_heading(1.25, false, 1. / 60., prefs);
        }
        assert_eq!(rig.heading, Some(1.25));
        let rest = |hz: f32| {
            let mut rig = Rig::default();
            rig.ease_heading(0., false, 0., prefs);
            let mut h = 0.;
            for _ in 0..(hz / 6.) as usize {
                h = rig.ease_heading(2., false, 1. / hz, prefs);
            }
            h
        };
        for hz in [30., 144., 240.] {
            assert!((rest(hz) - rest(60.)).abs() < 1e-3, "{hz}");
        }
        // Setting off the other way from rest turns from the rest facing.
        let h = rig.ease_heading(1.25 - 3., true, 1. / 60., prefs);
        assert!((h - (1.25 - 1.2)).abs() < 1e-4, "{h}");
        // 30 Hz and 120 Hz agree after a quarter second.
        let turn = |hz: f32| {
            let mut rig = Rig::default();
            rig.ease_heading(0., true, 0., prefs);
            let mut h = 0.;
            for _ in 0..(hz / 8.) as usize {
                h = rig.ease_heading(2., true, 1. / hz, prefs);
            }
            h
        };
        assert!((turn(40.) - turn(120.)).abs() < 1e-3);
    }
}
