//! How often a scene NPC's body is posed (skinned on the CPU and its mesh
//! rebuilt). Presentation only: the host, positions and every rule are
//! untouched.
//!
//! Posing every nearby resident every frame cost about half of a town
//! frame. A body on screen within [`NEAR`] is posed every frame; one on
//! screen farther away at most [`MIDDLE_RATE`] times a second, and beyond
//! [`MIDDLE`] at most [`FAR_RATE`] times; one off
//! screen (the camera culled it the frame before) at most [`HIDDEN_RATE`]
//! times a second, so its clips and blinks keep going for when it comes
//! into view. A pose that waited is given every second it waited, so its
//! clips keep their timing. Party companions are posed every frame.
//! Off-screen bodies are spread over the frames by their id, so a crowd
//! made on one frame does not all pose on the same later frame.

/// Within this many yalms of the character, a body on screen is posed
/// every frame.
pub const NEAR: f32 = 20.;
/// Poses a second for a body on screen beyond [`NEAR`].
pub const MIDDLE_RATE: f32 = 30.;
/// Where a body on screen counts as far.
pub const MIDDLE: f32 = 45.;
/// Poses a second for a body on screen beyond [`MIDDLE`].
pub const FAR_RATE: f32 = 15.;
/// Poses a second for a body off screen.
pub const HIDDEN_RATE: f32 = 2.;

/// How a body is seen this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Seen {
    /// Posed every frame whatever the view (a party companion).
    Always,
    /// On screen, at this distance from the character.
    OnScreen(f32),
    /// Culled from the last frame's view.
    Hidden,
}

impl Seen {
    /// The shortest time between two poses.
    pub fn interval(self) -> f32 {
        match self {
            Self::Always => 0.,
            Self::OnScreen(d) if d <= NEAR => 0.,
            Self::OnScreen(d) if d <= MIDDLE => 1. / MIDDLE_RATE,
            Self::OnScreen(_) => 1. / FAR_RATE,
            Self::Hidden => 1. / HIDDEN_RATE,
        }
    }
}

/// One body's posing clock.
#[derive(Clone, Copy, Debug, Default)]
pub struct PoseClock {
    posed: bool,
    /// Seconds since the last pose.
    wait: f32,
    /// Seconds since the first pose.
    age: f64,
}

impl PoseClock {
    /// Advance by `dt`: `Some(seconds)` to pose now with every second since
    /// the last pose, or `None` to keep the last pose this frame. The first
    /// call always poses; a body seen at a lower rate poses when its age
    /// passes one of its interval's marks, offset by its id (eight offsets),
    /// so bodies made together do not pose together.
    pub fn due(&mut self, id: u32, dt: f32, seen: Seen) -> Option<f32> {
        let dt = if dt.is_finite() { dt.max(0.) } else { 0. };
        self.wait += dt;
        if !self.posed {
            self.posed = true;
            return Some(std::mem::take(&mut self.wait));
        }
        let before = self.age;
        self.age += f64::from(dt);
        let interval = f64::from(seen.interval());
        if interval > 0. {
            let offset = f64::from(id % 8) / 8. * interval;
            let mark = |t: f64| ((t + offset) / interval).floor();
            if mark(self.age) == mark(before) && f64::from(self.wait) < 2. * interval {
                return None;
            }
        }
        Some(std::mem::take(&mut self.wait))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: f32 = 1. / 60.;

    fn poses(id: u32, seen: Seen, frames: usize) -> (usize, f32) {
        let mut c = PoseClock::default();
        let mut n = 0;
        let mut given = 0.;
        for _ in 0..frames {
            if let Some(dt) = c.due(id, FRAME, seen) {
                n += 1;
                given += dt;
            }
        }
        (n, given)
    }

    /// Near bodies on screen and companions pose every frame; farther ones
    /// 30 and 15 times a second; hidden ones about twice a second.
    #[test]
    fn a_body_is_posed_by_how_it_is_seen() {
        assert_eq!(poses(1, Seen::Always, 120).0, 120);
        assert_eq!(poses(1, Seen::OnScreen(10.), 120).0, 120);
        assert_eq!(poses(1, Seen::OnScreen(NEAR), 120).0, 120);
        let middle = poses(1, Seen::OnScreen(30.), 120).0;
        assert!((55..=61).contains(&middle), "{middle}");
        let far = poses(1, Seen::OnScreen(60.), 120).0;
        assert!((29..=32).contains(&far), "{far}");
        let hidden = poses(0, Seen::Hidden, 120).0;
        assert!((4..=6).contains(&hidden), "{hidden}");
    }

    /// The seconds given add up to the time that passed (less the wait
    /// still pending), so clips keep their timing.
    #[test]
    fn the_time_given_is_the_time_that_passed() {
        for seen in [Seen::OnScreen(10.), Seen::OnScreen(90.), Seen::Hidden] {
            let mut c = PoseClock::default();
            let mut given = 0.;
            for _ in 0..600 {
                if let Some(dt) = c.due(0, FRAME, seen) {
                    given += dt;
                }
            }
            let passed = 600. * FRAME;
            assert!(given <= passed + 1e-3, "{seen:?} {given}");
            assert!(passed - given <= seen.interval() + FRAME + 1e-3, "{seen:?}");
        }
    }

    /// A crowd made on one frame does not pose together once hidden.
    #[test]
    fn hidden_bodies_spread_over_frames() {
        let mut clocks = [PoseClock::default(); 64];
        let mut per_frame = Vec::new();
        for f in 0..240 {
            let mut n = 0;
            for (i, c) in clocks.iter_mut().enumerate() {
                if c.due(i as u32, FRAME, Seen::Hidden).is_some() {
                    n += 1;
                }
            }
            if f > 0 {
                per_frame.push(n);
            }
        }
        let most = per_frame.iter().max().copied().unwrap();
        assert!(most <= 16, "{most} of 64 on one frame");
    }

    /// A first pose is never held back, and a broken frame time counts
    /// as none.
    #[test]
    fn the_first_pose_is_at_once() {
        let mut c = PoseClock::default();
        assert_eq!(c.due(3, FRAME, Seen::Hidden), Some(FRAME));
        let mut c = PoseClock::default();
        assert_eq!(c.due(0, f32::NAN, Seen::OnScreen(1.)), Some(0.));
    }
}
