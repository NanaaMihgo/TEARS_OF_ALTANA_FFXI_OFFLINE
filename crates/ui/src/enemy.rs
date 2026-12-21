//! The enemy gauge: the name and HP of the enemy being fought, by the party
//! list for as long as the fight lasts, whatever is targeted or locked on.
//!
//! ENGINE-AUTHORED: the original client shows an enemy's HP only in the
//! target window, so targeting something else hides it. Classic draws this
//! gauge only then (its target window, over the party list, already shows
//! the enemy while it is the target); Modern, whose target bar is at the top
//! of the screen, draws it for the whole fight.

/// What the enemy gauge shows (`None` on the HUD: no fight).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EnemyGauge {
    pub name: String,
    /// HP now and its maximum.
    pub hp: (u32, u32),
}

impl EnemyGauge {
    /// The HP left in percent; a living enemy never reads 0.
    pub fn percent(&self) -> u32 {
        let (now, max) = (self.hp.0.min(self.hp.1), self.hp.1.max(1));
        let percent = u64::from(now) * 100 / u64::from(max);
        (percent as u32).max(u32::from(now > 0))
    }
    /// The HP bar's fill (0..=1).
    pub fn fraction(&self) -> f32 {
        self.hp.0.min(self.hp.1) as f32 / self.hp.1.max(1) as f32
    }
    /// The sample the HUD layout editor places while there is no fight.
    pub fn sample() -> Self {
        Self {
            name: "Enemy".into(),
            hp: (1, 1),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_living_enemy_never_reads_zero_and_the_bar_stays_in_range() {
        let of = |hp| EnemyGauge {
            name: String::new(),
            hp,
        };
        assert_eq!(of((62, 100)).percent(), 62);
        assert_eq!(of((1, 5000)).percent(), 1);
        assert_eq!(of((0, 5000)).percent(), 0);
        assert_eq!(of((9, 5)).percent(), 100);
        assert_eq!(of((9, 5)).fraction(), 1.);
        assert_eq!(of((0, 0)).fraction(), 0.);
    }
}
