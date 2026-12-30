//! Authored durable character health and fixed-tick rest, not retail formulas.
//!
//! ENGINE-AUTHORED: a rest pulses every two seconds and each pulse restores
//! one point more than the last (5, 6, 7, ...). `resting` counts the ticks
//! since the rest began, so a saved rest keeps its place in that climb.
//!
//! MP comes back at the same pulses, as much as the HP; Clear Mind (its
//! levels, points and steps are BG-Wiki's facts) and worn gear add to it
//! ([`rest_mp`]). The original gives MP after 20 seconds and then every 10,
//! 12 and one more each time.
/// Ticks between rest pulses (two seconds at 60 Hz).
pub const REST_PULSE_TICKS: u16 = 120;
/// The first pulse's recovery; each later pulse adds one.
pub const REST_FIRST_PULSE: u16 = 5;
/// Clear Mind's levels by job, rank I first (LandSandBoat's `traits`, trait
/// 24; Blue Mage's comes from its set spells and stops at rank IV).
const CLEAR_MIND: [(crate::jobs::Job, &[u8]); 6] = {
    use crate::jobs::Job;
    [
        (Job::WhiteMage, &[20, 35, 50, 65, 80, 96]),
        (Job::BlackMage, &[15, 30, 45, 60, 75, 96]),
        (Job::RedMage, &[31, 53, 75, 91]),
        (Job::Summoner, &[15, 30, 45, 60, 70, 91]),
        (Job::Scholar, &[20, 35, 50, 65, 76, 96]),
        (Job::Geomancer, &[20, 40, 60, 80, 99]),
    ]
};
/// The most ranks of Clear Mind set blue magic gives.
pub const BLUE_CLEAR_MIND: u8 = 4;
/// The Clear Mind rank of these jobs at their levels (0: none).
pub fn clear_mind_rank(jobs: impl IntoIterator<Item = (crate::jobs::Job, u8)>) -> u8 {
    jobs.into_iter()
        .filter_map(|(job, level)| {
            let (_, ranks) = CLEAR_MIND.iter().find(|(j, _)| *j == job)?;
            Some(ranks.iter().filter(|l| **l <= level).count() as u8)
        })
        .max()
        .unwrap_or(0)
}
/// The MP the rest's `pulse`th pulse (from 1) gives with a Clear Mind rank:
/// [`REST_FIRST_PULSE`], 3 more a rank, and per further pulse 1 more (2 from
/// rank III, 3 from V, 4 from VI).
pub fn rest_mp(pulse: u16, rank: u8) -> u16 {
    let step: u16 = match rank {
        ..=2 => 1,
        3..=4 => 2,
        5 => 3,
        _ => 4,
    };
    // The steps stop with the climb of a very long rest.
    let steps = step.saturating_mul(pulse.saturating_sub(1));
    (REST_FIRST_PULSE + 3 * u16::from(rank)).saturating_add(steps)
}
/// The rest tick count stops climbing here (the pulse amount then holds).
const REST_TICK_LIMIT: u16 = REST_PULSE_TICKS * 480;
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RestMode {
    #[default]
    HpOnly,
    HpMp,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Health {
    pub hp: u16,
    pub resting: Option<u16>,
    pub rest_mode: RestMode,
}
impl Default for Health {
    fn default() -> Self {
        Self {
            hp: 100,
            resting: None,
            rest_mode: RestMode::HpOnly,
        }
    }
}
impl Health {
    pub fn validate(self) -> Result<(), String> {
        self.validate_for_cap(100)
    }
    pub fn validate_for_cap(self, cap: u16) -> Result<(), String> {
        if cap == 0
            || cap > crate::resources::MAX_RESOURCE
            || self.hp > cap
            || self.resting.is_some_and(|n| {
                n >= REST_TICK_LIMIT
                    || self.hp == 0
                    || (self.hp == cap && self.rest_mode == RestMode::HpOnly)
            })
        {
            return Err("Invalid saved health/rest phase.".into());
        }
        Ok(())
    }
    pub fn heal(&mut self, amount: u16) -> bool {
        self.heal_for_cap(amount, 100)
    }
    pub fn heal_for_cap(&mut self, amount: u16, cap: u16) -> bool {
        if self.hp == 0 || self.hp >= cap {
            return false;
        }
        self.hp = self.hp.saturating_add(amount).min(cap);
        if self.hp == cap && self.rest_mode == RestMode::HpOnly {
            self.resting = None;
        }
        true
    }
    /// True only on a recovery pulse. Old imported HP-only rests retain timing.
    pub fn tick(&mut self) -> bool {
        self.tick_for_cap(100)
    }
    pub fn tick_for_cap(&mut self, cap: u16) -> bool {
        self.rest_tick_for_cap(cap).is_some()
    }
    /// One rest tick; on a pulse, the amount it restored to HP (and that
    /// MP rest recovers with it).
    pub fn rest_tick_for_cap(&mut self, cap: u16) -> Option<u16> {
        let n = self.resting.as_mut()?;
        *n += 1;
        if *n % REST_PULSE_TICKS != 0 {
            return None;
        }
        let amount = rest_pulse_amount(*n / REST_PULSE_TICKS);
        if *n + 1 >= REST_TICK_LIMIT {
            *n -= REST_PULSE_TICKS;
        }
        self.heal_for_cap(amount, cap);
        Some(amount)
    }
    /// Which pulse (from 1) the rest has just reached, if any.
    pub fn rest_pulse(self) -> Option<u16> {
        let n = self.resting?;
        (n > 0 && n % REST_PULSE_TICKS == 0).then_some(n / REST_PULSE_TICKS)
    }
    /// Seconds into the current two-second rest pulse.
    pub fn rest_phase_seconds(self) -> Option<f32> {
        self.resting.map(|n| f32::from(n % REST_PULSE_TICKS) / 60.)
    }
    pub fn encode(self) -> [u8; 8] {
        let mut b = [0; 8];
        b[..2].copy_from_slice(&self.hp.to_le_bytes());
        b[2..4].copy_from_slice(&self.resting.unwrap_or(u16::MAX).to_le_bytes());
        b[4..6].copy_from_slice(&(u16::from(self.rest_mode == RestMode::HpMp)).to_le_bytes());
        b
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        Self::decode_for_cap(b, 100)
    }
    pub fn decode_for_cap(b: &[u8], cap: u16) -> Result<Self, String> {
        if b.len() != 8 || b[6..] != [0; 2] {
            return Err("Invalid health record.".into());
        }
        let phase = u16::from_le_bytes(b[2..4].try_into().unwrap());
        let h = Self {
            hp: u16::from_le_bytes(b[..2].try_into().unwrap()),
            resting: (phase != u16::MAX).then_some(phase),
            rest_mode: match u16::from_le_bytes(b[4..6].try_into().unwrap()) {
                0 => RestMode::HpOnly,
                1 => RestMode::HpMp,
                _ => return Err("Unknown recovery mode.".into()),
            },
        };
        h.validate_for_cap(cap)?;
        Ok(h)
    }
    pub fn label(self) -> String {
        self.label_for_cap(100)
    }
    pub fn label_for_cap(self, cap: u16) -> String {
        if self.hp == 0 {
            format!("HP 0/{cap} | Downed: R Return to spawn")
        } else if let Some(n) = self.resting {
            format!(
                "HP {}/{cap} | Resting {} {:.2}/2s | H/WASD Stop",
                self.hp,
                if self.rest_mode == RestMode::HpMp {
                    "HP/MP"
                } else {
                    "HP"
                },
                f32::from(n % REST_PULSE_TICKS) / 60.
            )
        } else {
            format!("HP {}/{cap} | H Rest | 1 Salve | 2 Medic Restore", self.hp)
        }
    }
    pub fn validate_context(
        self,
        round: Option<crate::practice::Round>,
        magic: crate::magic::Magic,
    ) -> Result<(), String> {
        self.validate_context_for_caps(round, magic, crate::resources::Caps::LEGACY)
    }
    pub fn validate_context_for_caps(
        self,
        round: Option<crate::practice::Round>,
        magic: crate::magic::Magic,
        caps: crate::resources::Caps,
    ) -> Result<(), String> {
        self.validate_context_with_recovery(round, magic, caps, false)
    }
    /// The authority proves another real recipient needs the same rest pulse.
    /// This never changes the saved phase or grants a recovery pulse on decode.
    pub fn validate_context_with_recovery(
        self,
        round: Option<crate::practice::Round>,
        magic: crate::magic::Magic,
        caps: crate::resources::Caps,
        other_recovery: bool,
    ) -> Result<(), String> {
        self.validate_for_cap(caps.hp)?;
        if self.resting.is_some() && self.hp == caps.hp && magic.mana == caps.mp && !other_recovery
        {
            return Err("Saved rest has no missing HP or MP.".into());
        }
        // A rest may begin during a fight, never with a swing under way.
        if round.is_some_and(|r| r.player_hp != self.hp)
            || (self.resting.is_some()
                && (magic.casting.is_some()
                    || round.is_some_and(|r| r.active() && r.player_swing.is_some())))
        {
            return Err("Saved health disagrees with combat/rest state.".into());
        }
        Ok(())
    }
}

/// The recovery of the `pulse`th pulse of a rest (counted from one).
pub fn rest_pulse_amount(pulse: u16) -> u16 {
    REST_FIRST_PULSE + pulse.saturating_sub(1)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clear_mind_ranks_and_the_mp_they_give() {
        use crate::jobs::Job;
        let rank = |j, l| clear_mind_rank([(j, l)]);
        assert_eq!(
            [19, 20, 50, 95, 96].map(|l| rank(Job::WhiteMage, l)),
            [0, 1, 3, 5, 6]
        );
        assert_eq!([30, 31, 99].map(|l| rank(Job::RedMage, l)), [0, 1, 4]);
        assert_eq!(rank(Job::Warrior, 99), 0);
        // The better of the main and the support job.
        assert_eq!(
            clear_mind_rank([(Job::RedMage, 60), (Job::BlackMage, 60)]),
            4
        );
        let first = [0, 1, 2, 3, 4, 5, 6].map(|r| rest_mp(1, r));
        assert_eq!(first, [5, 8, 11, 14, 17, 20, 23]);
        let step = [0, 1, 2, 3, 4, 5, 6].map(|r| rest_mp(2, r) - rest_mp(1, r));
        assert_eq!(step, [1, 1, 1, 2, 2, 3, 4]);
    }
    #[test]
    fn a_very_long_rest_keeps_its_two_second_clock() {
        let mut h = Health {
            resting: Some(REST_TICK_LIMIT - 5),
            ..Health::default()
        };
        let mut last = None;
        for now in 0..6000u32 {
            h.rest_tick_for_cap(1);
            if h.rest_pulse().is_some() {
                assert!(last.is_none_or(|l| now - l == 120));
                last = Some(now);
            }
        }
        assert!(last.is_some());
    }

    #[test]
    fn rest_cannot_revive_or_overflow_and_records_are_bounded() {
        for hp in [0, 100, 101] {
            assert!(Health {
                hp,
                resting: Some(0),
                rest_mode: RestMode::HpOnly
            }
            .validate()
            .is_err());
        }
        let mut downed = Health {
            hp: 0,
            resting: None,
            rest_mode: crate::health::RestMode::HpOnly,
        };
        assert!(!downed.heal(30));
        assert_eq!(Health::decode(&downed.encode()).unwrap(), downed);
        let mut h = Health {
            hp: 98,
            resting: Some(119),
            rest_mode: crate::health::RestMode::HpOnly,
        };
        h.tick();
        assert_eq!(h, Health::default());
        let mut bad = h.encode();
        bad[4] = 2;
        assert!(Health::decode(&bad).is_err());
        assert!(Health::decode(&bad[..7]).is_err());
        assert!(Health {
            hp: 50,
            resting: Some(REST_TICK_LIMIT),
            rest_mode: crate::health::RestMode::HpOnly,
        }
        .validate()
        .is_err());
    }
    #[test]
    fn each_rest_pulse_restores_one_more_than_the_last() {
        let mut h = Health {
            hp: 1,
            resting: Some(0),
            rest_mode: RestMode::HpMp,
        };
        let mut pulses = Vec::new();
        for _ in 0..REST_PULSE_TICKS * 4 {
            pulses.extend(h.rest_tick_for_cap(1000));
            assert_eq!(Health::decode_for_cap(&h.encode(), 1000).unwrap(), h);
        }
        assert_eq!(pulses, [5, 6, 7, 8]);
        assert_eq!(h.hp, 1 + 5 + 6 + 7 + 8);
        // A very long rest holds about its last amount and stays a valid record.
        h.resting = Some(REST_TICK_LIMIT - 1);
        let top = h.rest_tick_for_cap(9999).unwrap();
        for _ in 0..REST_PULSE_TICKS * 3 {
            if let Some(amount) = h.rest_tick_for_cap(9999) {
                // It falls back by the ten seconds of one MP pulse.
                assert!((top - 5..=top).contains(&amount));
            }
            h.validate_for_cap(9999).unwrap();
        }
    }
}
