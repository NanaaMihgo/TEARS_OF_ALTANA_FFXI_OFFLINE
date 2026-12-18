//! Scheduler op 0x5E: knock the other actor back from the routine's own
//! actor, or pull it in. Read from the client's behaviour (described in the
//! engine's own words):
//!
//! - Words: word 1 low half 0 = the action's knockback level, nonzero = the
//!   explicit values that follow; word 1 high half nonzero = pull toward the
//!   own actor instead of pushing away; word 2 the decay (per second, a
//!   sixtieth of it per tick), word 3 the speed per tick, word 4 the hold
//!   (ticks at full speed; 0 counts as 1).
//! - The other actor moves along own -> other by its speed every tick; once
//!   the hold has run out the speed shrinks by the decay fraction each tick
//!   until it is tiny. A pull is refused within 0.81 of the own actor.
//! - The action's level comes from the server's per-target action record;
//!   levels 1..7 use a built-in table, 0 and 8 and up do nothing. With no
//!   action record at all the client uses level 1.
//! - The other actor also plays a clip family chosen by which side the own
//!   actor stands on: in front `bb0?` (thrown backward), behind `bf0?`; a
//!   pull swaps the two.
//!
//! The engine presents the push as a displacement of the drawn body only
//! (the host keeps the authoritative position). Once the push has settled
//! the body eases back to the host's position over [`RETURN_TICKS`]
//! (ENGINE-AUTHORED; a server would move the actor there itself).

/// Ticks the drawn body takes to ease back once the push has settled
/// (ENGINE-AUTHORED).
pub const RETURN_TICKS: u16 = 30;
/// How near the own actor a pull may bring the other actor.
pub const PULL_NEAREST: f32 = 0.81;
/// The speed below which the push has settled (ENGINE: the client's
/// "tiny" threshold was not read).
const SETTLED_SPEED: f32 = 0.001;
/// The longest push simulated, in ticks.
const MAX_TICKS: u16 = 600;

/// One push: units per tick, decay fraction per tick after the hold, and
/// the hold in ticks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Push {
    pub speed: f32,
    pub decay: f32,
    pub hold: u16,
}

impl Push {
    /// The client's table for an action's knockback level (1..7); `None`
    /// for 0 and 8 and up.
    pub fn level(level: u8) -> Option<Self> {
        let (speed, decay, hold) = match level {
            1 => (1. / 12., 0.075, 5),
            2 => (1. / 6., 0.15, 5),
            3 => (1. / 6., 0.15, 10),
            4 => (1. / 6., 0.15, 20),
            5 => (1. / 6., 0.125, 30),
            6 => (1. / 6., 0.10, 35),
            7 => (1. / 6., 0.05, 45),
            _ => return None,
        };
        Some(Self { speed, decay, hold })
    }
    /// The explicit form: words 2 (decay per second), 3 (speed per tick)
    /// and 4 (hold ticks), as floats.
    pub fn explicit(decay: f32, speed: f32, hold: f32) -> Option<Self> {
        if !(decay.is_finite() && speed.is_finite() && hold.is_finite()) || speed <= 0. {
            return None;
        }
        Some(Self {
            speed: speed.min(2.),
            decay: (decay / 60.).clamp(0., 1.),
            hold: (hold.max(1.) as u16).clamp(1, MAX_TICKS),
        })
    }
    /// The speed during tick `n` (0-based).
    fn speed_at(self, n: u16) -> f32 {
        if n < self.hold {
            self.speed
        } else {
            self.speed * (1. - self.decay).powi(i32::from(n - self.hold + 1))
        }
    }
    /// The tick count after which the push has settled.
    pub fn settled(self) -> u16 {
        (0..MAX_TICKS)
            .find(|n| self.speed_at(*n) < SETTLED_SPEED)
            .unwrap_or(MAX_TICKS)
    }
    /// How far the push has moved the body after `ticks` (fractions
    /// interpolate within a tick).
    pub fn distance(self, ticks: f32) -> f32 {
        if ticks.is_nan() || ticks <= 0. {
            return 0.;
        }
        let end = self.settled();
        let ticks = ticks.min(f32::from(end));
        let whole = ticks.floor() as u16;
        let mut out: f32 = (0..whole).map(|n| self.speed_at(n)).sum();
        if whole < end {
            out += self.speed_at(whole) * (ticks - f32::from(whole));
        }
        out
    }
    /// The whole distance of the push.
    pub fn total(self) -> f32 {
        self.distance(f32::from(self.settled()))
    }
    /// The drawn displacement `ticks` after the push started: the push, then
    /// an eased return to the host's position; `None` once it is over.
    pub fn presented(self, ticks: f32) -> Option<f32> {
        if ticks.is_nan() {
            return None;
        }
        let settled = f32::from(self.settled());
        if ticks < settled {
            return Some(self.distance(ticks));
        }
        let back = (ticks - settled) / f32::from(RETURN_TICKS);
        if back >= 1. {
            return None;
        }
        let eased = back * back * (3. - 2. * back);
        Some(self.total() * (1. - eased))
    }
    /// The whole presentation's length in ticks.
    pub fn length(self) -> u16 {
        self.settled().saturating_add(RETURN_TICKS)
    }
}

/// The clip family the pushed actor plays: `bb0?` when the own actor stands
/// in front of it (it is thrown backward), `bf0?` when behind; a pull swaps
/// them.
pub fn clip_family(own_in_front: bool, pull: bool) -> [u8; 4] {
    if own_in_front != pull {
        *b"bb0?"
    } else {
        *b"bf0?"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_follow_the_client_table() {
        assert!(Push::level(0).is_none());
        assert!(Push::level(8).is_none());
        let one = Push::level(1).unwrap();
        assert_eq!(one.hold, 5);
        let seven = Push::level(7).unwrap();
        // Higher levels carry farther.
        let mut last = 0.;
        for level in 1..=7 {
            let total = Push::level(level).unwrap().total();
            assert!(total > last, "level {level}");
            last = total;
        }
        assert!(seven.total() > one.total());
    }

    #[test]
    fn the_common_explicit_push_moves_about_six_tenths() {
        // Data's common values: decay 12, speed 0.125, hold 0 (as 1).
        let p = Push::explicit(12., 0.125, 0.).unwrap();
        assert_eq!(p.hold, 1);
        assert!((p.decay - 0.2).abs() < 1e-6);
        assert!((p.total() - 0.625).abs() < 0.01, "{}", p.total());
        assert_eq!(p.distance(0.), 0.);
        assert!((p.distance(1.) - 0.125).abs() < 1e-6);
        assert!((p.distance(0.5) - 0.0625).abs() < 1e-6);
        assert!(Push::explicit(12., 0., 0.).is_none());
        assert!(Push::explicit(f32::NAN, 0.1, 0.).is_none());
    }

    #[test]
    fn the_presented_push_eases_back_and_ends() {
        let p = Push::level(3).unwrap();
        let settled = f32::from(p.settled());
        let mut last = 0.;
        for t in 0..p.settled() {
            let d = p.presented(f32::from(t)).unwrap();
            assert!(d >= last);
            last = d;
        }
        assert!((p.presented(settled).unwrap() - p.total()).abs() < 1e-4);
        let half = p.presented(settled + f32::from(RETURN_TICKS) / 2.).unwrap();
        assert!((half - p.total() / 2.).abs() < 1e-3);
        assert!(p.presented(f32::from(p.length())).is_none());
        assert!(p.presented(f32::NAN).is_none());
    }

    #[test]
    fn clip_family_by_side_and_pull() {
        assert_eq!(clip_family(true, false), *b"bb0?");
        assert_eq!(clip_family(false, false), *b"bf0?");
        assert_eq!(clip_family(true, true), *b"bf0?");
        assert_eq!(clip_family(false, true), *b"bb0?");
    }
}
