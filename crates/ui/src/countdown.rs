//! The countdown window's view: the time left of the battlefield (or other
//! timed content) the character is inside, as the original client shows it
//! while a battlefield's time limit runs. The viewer fills it from the
//! host's state; Classic draws it in `game::countdown`, Modern in
//! `modern::countdown`.
//!
//! The client's drawing (its countdown window): the time as "M:SS" (from an
//! hour "H:MM:SS"), right-aligned, white; under the warning (a minute) red
//! and pulsing: bright when each second begins, fading over about 0.6 s,
//! bright again before the next; "0:00" grey. An hourglass stands at the
//! window's left. ENGINE-AUTHORED: the defeat count beside the hourglass
//! (Modern: the content's name too).

/// The countdown to draw.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Countdown {
    /// ENGINE-AUTHORED: what the limit belongs to ("Battlefield", ...).
    pub label: String,
    /// The seconds left (rounded up).
    pub seconds: u32,
    /// The time limit, seconds (at least `seconds`).
    pub limit: u32,
    /// Under the warning: red and pulsing.
    pub warning: bool,
    /// Tenths of the shown second gone by (0..10): the pulse's phase.
    pub pulse: u8,
    /// Monsters (or targets) defeated and how many must fall.
    pub defeated: Option<(u32, u32)>,
}

/// The pulse's steps a second ([`Countdown::pulse`]).
pub const PULSE_STEPS: u8 = 10;

impl Countdown {
    /// The time as the client writes it.
    pub fn time(&self) -> String {
        clock(self.seconds)
    }
    /// The label with the defeat count: "Battlefield 2/5".
    pub fn heading(&self) -> String {
        match self.defeated {
            Some((d, n)) => format!("{} {d}/{n}", self.label),
            None => self.label.clone(),
        }
    }
    /// The time's colour (straight RGBA, 0..1): white; red under the
    /// warning, its alpha the pulse; grey at zero.
    pub fn tint(&self) -> [f32; 4] {
        if self.seconds == 0 {
            [0.75, 0.75, 0.75, 1.]
        } else if self.warning {
            [1., 0.5, 0.5, pulse_alpha(self.pulse)]
        } else {
            [1., 1., 1., 1.]
        }
    }
    /// The fraction of the limit left (0..=1).
    pub fn fraction(&self) -> f32 {
        if self.limit == 0 {
            return 0.;
        }
        (self.seconds as f32 / self.limit as f32).clamp(0., 1.)
    }
}

/// The time as the client writes it: "H:MM:SS" from an hour up, else
/// "M:SS".
pub fn clock(seconds: u32) -> String {
    if seconds >= 3600 {
        format!(
            "{}:{:02}:{:02}",
            seconds / 3600,
            seconds / 60 % 60,
            seconds % 60
        )
    } else {
        format!("{}:{:02}", seconds / 60, seconds % 60)
    }
}

/// The warning's opacity `pulse` tenths into a second: the client sets the
/// time's alpha to 255 as each second begins and lowers it by 6 a 60th of
/// a second, back to 255 once under 32; 128 is opaque.
pub fn pulse_alpha(pulse: u8) -> f32 {
    let ticks = f32::from(pulse.min(PULSE_STEPS - 1)) * 6.;
    // The first fade reaches 32 after (255 - 32) / 6 ticks.
    let wrap = (255. - 32.) / 6.;
    let fade = if ticks < wrap { ticks } else { ticks - wrap };
    ((255. - 6. * fade).min(128.) / 128.).clamp(0., 1.)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_clock_reads_as_the_clients() {
        assert_eq!(clock(0), "0:00");
        assert_eq!(clock(59), "0:59");
        assert_eq!(clock(61), "1:01");
        assert_eq!(clock(3599), "59:59");
        assert_eq!(clock(3600), "1:00:00");
        assert_eq!(clock(5400 + 7), "1:30:07");
    }

    #[test]
    fn the_warning_pulses_and_the_end_is_grey() {
        // Bright as the second begins, dimmer through it, bright again.
        assert_eq!(pulse_alpha(0), 1.);
        assert!(pulse_alpha(4) < 0.9 && pulse_alpha(6) < pulse_alpha(4));
        assert_eq!(pulse_alpha(7), 1.);
        assert_eq!(pulse_alpha(200), pulse_alpha(9));
        let mut c = Countdown {
            label: "Battlefield".into(),
            seconds: 30,
            limit: 1800,
            warning: true,
            pulse: 5,
            defeated: Some((2, 5)),
        };
        assert_eq!(c.tint()[..3], [1., 0.5, 0.5]);
        assert!(c.tint()[3] < 1.);
        assert_eq!(c.heading(), "Battlefield 2/5");
        assert_eq!(c.time(), "0:30");
        c.seconds = 0;
        assert_eq!(c.tint(), [0.75, 0.75, 0.75, 1.]);
        c.seconds = 900;
        c.warning = false;
        assert_eq!(c.tint(), [1.; 4]);
        assert_eq!(c.fraction(), 0.5);
    }
}
