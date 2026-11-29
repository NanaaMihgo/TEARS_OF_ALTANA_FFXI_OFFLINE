//! Authored accelerated simulation calendar. No retail epoch/weather claim.
pub const TICKS_PER_MINUTE: u64 = 144; // fixed 60 Hz, 25 game seconds / real second
const MINUTES_PER_DAY: u64 = 1440;
pub const CYCLE_TICKS: u64 = TICKS_PER_MINUTE * MINUTES_PER_DAY * 360 * 65535;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WorldClock {
    ticks: u64,
}
impl Default for WorldClock {
    fn default() -> Self {
        Self {
            ticks: 480 * TICKS_PER_MINUTE,
        }
    }
}
impl WorldClock {
    pub fn decode(ticks: u64) -> Option<Self> {
        (ticks < CYCLE_TICKS).then_some(Self { ticks })
    }
    pub fn ticks(self) -> u64 {
        self.ticks
    }
    pub fn tick(&mut self) {
        self.ticks = (self.ticks + 1) % CYCLE_TICKS;
    }
    pub fn calendar(self) -> crate::VanadielTime {
        let minutes = self.ticks / TICKS_PER_MINUTE;
        let days = minutes / MINUTES_PER_DAY;
        crate::VanadielTime {
            game_minute: (minutes % MINUTES_PER_DAY) as u32,
            day: (days % 30 + 1) as u8,
            month: (days / 30 % 12 + 1) as u8,
            year: (days / 360 + 1) as u16,
            wind: 0,
        }
    }
    pub fn phase(self) -> f32 {
        (self.ticks % (TICKS_PER_MINUTE * MINUTES_PER_DAY)) as f32
            / (TICKS_PER_MINUTE * MINUTES_PER_DAY) as f32
    }
    pub fn daylight(self) -> f32 {
        let sun = (std::f32::consts::TAU * (self.phase() - 0.25)).sin();
        let t = ((sun + 0.15) / 1.15).clamp(0., 1.);
        t * t * (3. - 2. * t)
    }
    pub fn label(self) -> String {
        let t = self.calendar();
        format!(
            "World {:04}/{:02}/{:02} {:02}:{:02}",
            t.year,
            t.month,
            t.day,
            t.game_minute / 60,
            t.game_minute % 60
        )
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fixed_ticks_roll_calendar_and_cycle_without_drift() {
        let mut clock = WorldClock::default();
        for _ in 0..144 {
            clock.tick();
        }
        assert_eq!(clock.calendar().game_minute, 481);
        let mut midnight = WorldClock::decode(144 * 1440 - 1).unwrap();
        midnight.tick();
        assert_eq!(midnight.calendar().day, 2);
        assert_eq!(midnight.calendar().game_minute, 0);
        let month = WorldClock::decode(144 * 1440 * 30).unwrap().calendar();
        assert_eq!((month.year, month.month, month.day), (1, 2, 1));
        let year = WorldClock::decode(144 * 1440 * 360).unwrap().calendar();
        assert_eq!((year.year, year.month, year.day), (2, 1, 1));
        let mut end = WorldClock::decode(CYCLE_TICKS - 1).unwrap();
        end.tick();
        assert_eq!(end.ticks(), 0);
        assert!(WorldClock::decode(CYCLE_TICKS).is_none());
        assert!(WorldClock::decode(u64::MAX).is_none());
    }
    #[test]
    fn daylight_is_bounded_and_continuous_at_day_boundary() {
        let noon = WorldClock::decode(720 * 144).unwrap();
        let night = WorldClock::decode(0).unwrap();
        assert!(noon.daylight() > 0.99);
        assert_eq!(night.daylight(), 0.);
        for tick in (0..144 * 1440).step_by(31) {
            assert!((0.0..=1.0).contains(&WorldClock::decode(tick).unwrap().daylight()));
        }
        assert!(
            (WorldClock::decode(144 * 1440 - 1).unwrap().daylight() - night.daylight()).abs()
                < 0.001
        );
    }
}
