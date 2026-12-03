//! Monsters that rise again where they fell (a monster's reraise).
//!
//! A reraise rule says how many times a monster may rise, the chance each
//! fall has to raise it while it has rises left, the share of its HP it
//! stands with, and how long after the fall it stands. A fall that raises
//! the monster is not its last: content counts only its last fall (the one
//! that does not raise it) as its defeat, as LandSandBoat's Aern family
//! does (`scripts/mixins/families/aern.lua`, read as a behaviour reference
//! at commit a1f2e77d; no code copied: a fall rises with a chance while the
//! monster's rises last, at full HP 12 seconds later, set on its foe again).
//!
//! The rule is data of the content that uses it (Limbus's sectors' `reraise`
//! rows, `crate::limbus_sectors`); the authority stands a risen body where
//! it fell and sets it on the character (`authority::reraise_actions`).
//! The draw is the content's: [`Reraise::rises`] takes a roll the caller
//! draws from its own seed, so a run's rises repeat with its seed.

/// Ticks a second (the authority's 60 Hz).
const SECOND: u32 = 60;

/// The most rises a rule may give.
pub const MAX_TIMES: u8 = 99;
/// The longest wait from a fall to the rising (seconds).
pub const MAX_SECONDS: u16 = 600;

/// A reraise rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reraise {
    /// The most times a monster rises (1 to [`MAX_TIMES`]).
    pub times: u8,
    /// The chance a fall raises it while it has rises left, in percent (1
    /// to 100: 100 raises it every time until its rises are spent).
    pub chance: u8,
    /// Its HP as it stands, in percent of its most (1 to 100).
    pub hp: u8,
    /// Seconds from the fall to the rising (1 to [`MAX_SECONDS`]).
    pub seconds: u16,
}

impl Reraise {
    /// A rule from its table words: times, chance (percent), HP (percent)
    /// and seconds. Anything out of bounds is refused.
    pub fn parse(times: &str, chance: &str, hp: &str, seconds: &str) -> Result<Self, String> {
        let number = |s: &str, what: &str, lo: u32, hi: u32| {
            s.parse::<u32>()
                .ok()
                .filter(|n| (lo..=hi).contains(n))
                .ok_or_else(|| format!("reraise {what} {s:?}: expected {lo} to {hi}"))
        };
        Ok(Self {
            times: number(times, "times", 1, u32::from(MAX_TIMES))? as u8,
            chance: number(chance, "chance", 1, 100)? as u8,
            hp: number(hp, "hp", 1, 100)? as u8,
            seconds: number(seconds, "seconds", 1, u32::from(MAX_SECONDS))? as u16,
        })
    }
    /// Whether a fall raises a monster that has risen `risen` times
    /// before, with `roll` the caller's draw (any value; its remainder by
    /// 100 is compared with the chance).
    pub fn rises(self, risen: u8, roll: u64) -> bool {
        risen < self.times && roll % 100 < u64::from(self.chance)
    }
    /// The wait from the fall to the rising, in 60 Hz ticks.
    pub fn delay_ticks(self) -> u32 {
        u32::from(self.seconds) * SECOND
    }
    /// The HP a risen monster whose most is `max` stands with (at least 1,
    /// at most `max`).
    pub fn hp_of(self, max: u16) -> u16 {
        ((u32::from(max) * u32::from(self.hp)) / 100).clamp(1, u32::from(max.max(1))) as u16
    }
}

/// How long a risen monster cannot act (LandSandBoat stuns a risen Aern
/// for 3 seconds: `mob:stun(3000)` in the Aern family mixin and the
/// Garden's Ix'aern's script), in 60 Hz ticks.
pub const STUN_TICKS: u64 = 3 * SECOND as u64;

/// The risen monsters that cannot act yet: each with the tick its stun
/// ends. Session only, never saved: a restore or a new area clears it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Stuns {
    until: Vec<(u32, u64)>,
}

impl Stuns {
    /// Monster `id` rose at tick `now`: it cannot act for [`STUN_TICKS`].
    pub fn rose(&mut self, id: u32, now: u64) {
        self.until.retain(|(i, until)| *i != id && *until > now);
        if self.until.len() < crate::area::MAX_ACTORS {
            self.until.push((id, now.saturating_add(STUN_TICKS)));
        }
    }
    /// Whether monster `id` cannot act at tick `now`.
    pub fn stunned(&self, id: u32, now: u64) -> bool {
        self.until.iter().any(|(i, until)| *i == id && now < *until)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_risen_monster_cannot_act_for_three_seconds() {
        let mut s = Stuns::default();
        assert!(!s.stunned(7, 100));
        s.rose(7, 100);
        assert!(s.stunned(7, 100));
        assert!(s.stunned(7, 100 + STUN_TICKS - 1));
        assert!(!s.stunned(7, 100 + STUN_TICKS));
        assert!(!s.stunned(8, 101));
        // A later rise holds it again; ended stuns are dropped.
        s.rose(8, 1000);
        s.rose(7, 1000);
        assert_eq!(s.until.len(), 2);
        assert!(s.stunned(7, 1000 + STUN_TICKS - 1));
    }

    /// The Aern's rule: up to five rises, 40 percent a fall, full HP, 12
    /// seconds.
    fn aern() -> Reraise {
        Reraise::parse("5", "40", "100", "12").unwrap()
    }

    #[test]
    fn a_rule_reads_its_four_words() {
        assert_eq!(
            aern(),
            Reraise {
                times: 5,
                chance: 40,
                hp: 100,
                seconds: 12,
            }
        );
        assert_eq!(aern().delay_ticks(), 12 * 60);
        assert_eq!(Reraise::parse("99", "100", "1", "600").unwrap().times, 99);
    }

    #[test]
    fn a_malformed_rule_is_refused() {
        for words in [
            ["0", "40", "100", "12"],
            ["100", "40", "100", "12"],
            ["5", "0", "100", "12"],
            ["5", "101", "100", "12"],
            ["5", "40", "0", "12"],
            ["5", "40", "101", "12"],
            ["5", "40", "100", "0"],
            ["5", "40", "100", "601"],
            ["five", "40", "100", "12"],
            ["5", "-40", "100", "12"],
            ["5", "40", "", "12"],
            ["5", "40", "100", "1.5"],
        ] {
            assert!(
                Reraise::parse(words[0], words[1], words[2], words[3]).is_err(),
                "{words:?}"
            );
        }
    }

    #[test]
    fn a_fall_rises_by_its_chance_while_rises_last() {
        let r = aern();
        // The roll's remainder by 100 against 40 percent.
        assert!(r.rises(0, 39));
        assert!(!r.rises(0, 40));
        assert!(r.rises(4, 1_000_000_039));
        assert!(!r.rises(4, 99));
        // Its five rises spent: no roll raises it.
        assert!(!r.rises(5, 0));
        assert!(!r.rises(u8::MAX, 0));
        // A sure rule raises it every time until its rises are spent.
        let sure = Reraise::parse("2", "100", "50", "1").unwrap();
        assert!((0..100).all(|roll| sure.rises(0, roll) && sure.rises(1, roll)));
        assert!(!sure.rises(2, 0));
        // Over many rolls about the chance's share rise.
        let rose = (0..10_000u64)
            .filter(|n| r.rises(0, n.wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 7))
            .count();
        assert!((3_500..4_500).contains(&rose), "{rose}");
    }

    #[test]
    fn a_risen_monster_stands_with_its_share_of_hp() {
        assert_eq!(aern().hp_of(1200), 1200);
        let half = Reraise::parse("1", "100", "50", "10").unwrap();
        assert_eq!(half.hp_of(1200), 600);
        assert_eq!(half.hp_of(1), 1);
        assert_eq!(Reraise::parse("1", "100", "1", "10").unwrap().hp_of(50), 1);
        assert_eq!(half.hp_of(0), 1);
    }
}
