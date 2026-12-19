//! The battlefield countdown as the HUD shows it: the host's time left
//! (`world_core::countdown`) in the interface's view (`ui::countdown`).
use super::*;

/// The interface's view of the host's countdown `c`.
pub fn view(c: world_core::countdown::Countdown) -> ui::countdown::Countdown {
    use world_core::countdown::SECOND;
    ui::countdown::Countdown {
        label: c.kind.label().into(),
        seconds: c.seconds(),
        limit: c.limit.div_ceil(SECOND),
        warning: c.warning(),
        pulse: (c.into_second() * u32::from(ui::countdown::PULSE_STEPS) / SECOND) as u8,
        defeated: c.defeated,
    }
}

impl PlayState {
    /// The countdown to show this frame: the content's time left while its
    /// limit runs; while the layout editor is open, a sample to place.
    pub fn field_countdown(&self, sample: bool) -> Option<ui::countdown::Countdown> {
        self.countdown().map(view).or_else(|| {
            sample.then(|| ui::countdown::Countdown {
                label: "Battlefield".into(),
                seconds: 30 * 60,
                limit: 30 * 60,
                ..Default::default()
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use world_core::countdown::{Countdown, Kind, SECOND};

    #[test]
    fn the_view_takes_the_time_the_warning_and_the_pulse() {
        let c = |left: u32| Countdown {
            kind: Kind::Assault,
            left,
            limit: 30 * 60 * SECOND,
            defeated: Some((1, 2)),
        };
        let v = view(c(30 * 60 * SECOND));
        assert_eq!(
            (v.seconds, v.limit, v.warning, v.pulse),
            (1800, 1800, false, 0)
        );
        assert_eq!(v.heading(), "Assault 1/2");
        assert_eq!(v.time(), "30:00");
        // Half a second into "0:42": red, the pulse half through.
        let v = view(c(41 * SECOND + 30));
        assert_eq!((v.seconds, v.warning, v.pulse), (42, true, 5));
        assert_eq!(v.time(), "0:42");
        let v = view(c(41 * SECOND + 1));
        assert_eq!(v.pulse, 9);
    }
}
