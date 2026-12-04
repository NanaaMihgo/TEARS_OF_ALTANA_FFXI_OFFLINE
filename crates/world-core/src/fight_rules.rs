//! Fight rules shared by the content that scripts a monster's fight with
//! the character: when a rule of a monster is due (`When`) and the timing
//! state of a run's rules (`Timers`).
//!
//! A Limbus sector's `fight` rows (`crate::limbus_sectors`) and an Assault
//! mission's `fight` rows (`crate::assault`) both name a monster, a
//! [`When`] and an action of their own (a Limbus group called or relayed,
//! crates emptied; an Assault monster warping, leaving or becoming
//! another). The table words are read here ([`When::parse`]), each table
//! refusing the kinds it does not run; a run keeps one [`Timers`] for its
//! rules and asks [`Timers::due`] each tick.
//!
//! The kinds (all times in seconds, the run's ticks at 60 a second):
//!
//! - `engage`: as it first fights the character (once a run).
//! - `afterN`: N seconds after its first engagement, while it fights (once).
//! - `eachN`: N seconds into each of its fights (once a fight: the count
//!   starts again when it next fights).
//! - `hpN` and `hpN/R`: its HP at N percent or below while it fights: once,
//!   and with `/R` again every R seconds after while it fights.
//! - `relay`: each moment it fights (a Limbus relay).
//! - `idleLO-HI`: LO to HI seconds into the run (drawn per run and rule by
//!   the run's seed), at the first moment after that it does not fight
//!   (once).
//! - `start`: as the run opens (once).

/// Ticks a second.
pub const SECOND: u32 = 60;

/// The most rules one run times.
pub const MAX_RULES: usize = 16;

/// The longest wait a rule may name, in seconds (an hour).
pub const MAX_SECONDS: u16 = 3600;

/// When a fight rule is due: each is a state of its monster, checked every
/// tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum When {
    /// It fights the character (once a run).
    Engage,
    /// This many seconds after its first engagement, while it fights (once).
    After(u16),
    /// This many seconds into each of its fights (once a fight).
    Each(u16),
    /// Its HP at `n` percent or below while it fights: once, and again every
    /// `repeat` seconds after while it fights (0: once).
    Hp(u8, u16),
    /// Each moment it fights (a `relay`).
    Relay,
    /// Between these seconds into the run (drawn), the first moment it does
    /// not fight (once).
    Idle(u16, u16),
    /// As the run opens (once).
    Start,
}

impl When {
    /// The table word: `engage`, `relay`, `start`, `afterN`, `eachN`,
    /// `hpN`, `hpN/R` or `idleLO-HI` (N, R, LO, HI in 1..=3600 seconds;
    /// N a percent in 1..=99 for `hp`; LO <= HI).
    pub fn parse(word: &str) -> Result<Self, String> {
        let bad = || {
            format!("fight rule {word:?}: expected engage, relay, start, afterN, eachN, hpN[/R] or idleLO-HI")
        };
        let seconds = |n: &str| {
            (!n.starts_with('+'))
                .then(|| n.parse::<u16>().ok())
                .flatten()
                .filter(|s| (1..=MAX_SECONDS).contains(s))
                .ok_or_else(bad)
        };
        Ok(match word {
            "engage" => Self::Engage,
            "relay" => Self::Relay,
            "start" => Self::Start,
            w if w.starts_with("after") => Self::After(seconds(&w["after".len()..])?),
            w if w.starts_with("each") => Self::Each(seconds(&w["each".len()..])?),
            w if w.starts_with("idle") => {
                let (lo, hi) = w["idle".len()..].split_once('-').ok_or_else(bad)?;
                let (lo, hi) = (seconds(lo)?, seconds(hi)?);
                if lo > hi {
                    return Err(bad());
                }
                Self::Idle(lo, hi)
            }
            w if w.starts_with("hp") => {
                let rest = &w["hp".len()..];
                let (pct, repeat) = match rest.split_once('/') {
                    Some((p, r)) => (p, seconds(r)?),
                    None => (rest, 0),
                };
                let pct = (!pct.starts_with('+'))
                    .then(|| pct.parse::<u8>().ok())
                    .flatten()
                    .filter(|p| (1..=99).contains(p))
                    .ok_or_else(bad)?;
                Self::Hp(pct, repeat)
            }
            _ => return Err(bad()),
        })
    }
    /// Whether the rule is checked while its monster fights the character
    /// (all but `idle` and `start`).
    pub fn in_fight(self) -> bool {
        !matches!(self, Self::Idle(..) | Self::Start)
    }
}

/// The timing state of a run's fight rules (rule `k`: the run's `k`th):
/// whether each fired, its monster's first engagement (and, for `each`,
/// the current fight's), its repeat's next due tick and an `idle` rule's
/// drawn tick. Session state, never saved.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Timers {
    /// The rules fired (bit `k`).
    fired: u32,
    /// Rule `k`'s monster's engagement (`clock + 1`; 0 not yet): its first,
    /// or for `each` its current fight's.
    since: [u32; MAX_RULES],
    /// Rule `k`'s next due tick (a repeat's, an `idle` rule's draw).
    next: [u32; MAX_RULES],
}

fn mix(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

impl Timers {
    /// The timers of a run opening with `rules` (an `idle` rule's tick
    /// drawn from `seed`).
    pub fn open(rules: impl IntoIterator<Item = When>, seed: u64) -> Self {
        let mut t = Self::default();
        for (k, w) in rules.into_iter().enumerate().take(MAX_RULES) {
            if let When::Idle(lo, hi) = w {
                let span = u64::from(hi - lo) + 1;
                let s = u32::from(lo) + (mix(seed ^ (k as u64) << 32) % span) as u32;
                t.next[k] = s * SECOND;
            }
        }
        t
    }
    /// Whether rule `k` fired.
    pub fn fired(&self, k: usize) -> bool {
        self.fired & (1 << k) != 0
    }
    /// Rule `k` (`when`) at run tick `clock`, its monster fighting the
    /// character at `pct` percent of its HP (`None`: not fighting): it
    /// notes the engagement and says whether the rule is due. A rule that
    /// acts calls [`Timers::fire`].
    pub fn due(&mut self, k: usize, when: When, clock: u32, pct: Option<u8>) -> bool {
        if k >= MAX_RULES {
            return false;
        }
        match (when, pct) {
            (When::Each(_), None) => self.since[k] = 0,
            (When::Each(_), Some(_)) if self.since[k] == 0 => {
                self.since[k] = clock + 1;
                self.fired &= !(1 << k);
            }
            (_, Some(_)) if self.since[k] == 0 => self.since[k] = clock + 1,
            _ => {}
        }
        let fired = self.fired(k);
        match when {
            When::Start => !fired,
            When::Idle(..) => !fired && pct.is_none() && clock >= self.next[k],
            _ => {
                let Some(pct) = pct else {
                    return false;
                };
                match when {
                    When::Engage => !fired,
                    When::After(secs) | When::Each(secs) => {
                        !fired && clock + 1 - self.since[k] >= u32::from(secs) * SECOND
                    }
                    When::Hp(n, repeat) => {
                        pct <= n && (!fired || repeat > 0 && clock >= self.next[k])
                    }
                    _ => true,
                }
            }
        }
    }
    /// Rule `k` (`when`) acted at run tick `clock`: it is fired, and a
    /// repeating `hp` rule's next turn is set.
    pub fn fire(&mut self, k: usize, when: When, clock: u32) {
        if k >= MAX_RULES {
            return;
        }
        self.fired |= 1 << k;
        if let When::Hp(_, repeat) = when {
            self.next[k] = clock + u32::from(repeat) * SECOND;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_words_parse_and_bad_ones_are_refused() {
        assert_eq!(When::parse("engage"), Ok(When::Engage));
        assert_eq!(When::parse("relay"), Ok(When::Relay));
        assert_eq!(When::parse("start"), Ok(When::Start));
        assert_eq!(When::parse("after124"), Ok(When::After(124)));
        assert_eq!(When::parse("each20"), Ok(When::Each(20)));
        assert_eq!(When::parse("hp25/300"), Ok(When::Hp(25, 300)));
        assert_eq!(When::parse("hp15"), Ok(When::Hp(15, 0)));
        assert_eq!(When::parse("idle600-1200"), Ok(When::Idle(600, 1200)));
        for bad in [
            "", "after", "after0", "after+5", "hp0", "hp100", "hp50/0", "idle9-3", "idle5",
            "each4000", "later",
        ] {
            assert!(When::parse(bad).is_err(), "{bad}");
        }
        assert!(When::Hp(1, 0).in_fight() && !When::Idle(1, 2).in_fight());
        assert!(!When::Start.in_fight());
    }

    #[test]
    fn rules_fall_due_as_their_monster_fights() {
        let rules = [
            When::Engage,
            When::After(2),
            When::Each(1),
            When::Hp(50, 3),
            When::Idle(5, 5),
            When::Start,
        ];
        let mut t = Timers::open(rules, 7);
        // Not fighting: only `start` is due (and `idle` once its time came).
        for (k, w) in rules.iter().enumerate() {
            assert_eq!(t.due(k, *w, 0, None), *w == When::Start, "{w:?}");
        }
        t.fire(5, When::Start, 0);
        assert!(!t.due(5, When::Start, 1, None));
        // Fighting at full HP from tick 10.
        assert!(t.due(0, When::Engage, 10, Some(100)));
        t.fire(0, When::Engage, 10);
        assert!(!t.due(0, When::Engage, 11, Some(100)));
        assert!(!t.due(1, When::After(2), 10, Some(100)));
        assert!(!t.due(1, When::After(2), 129, Some(100)));
        assert!(t.due(1, When::After(2), 130, Some(100)));
        assert!(!t.due(3, When::Hp(50, 3), 10, Some(51)));
        assert!(t.due(3, When::Hp(50, 3), 11, Some(50)));
        t.fire(3, When::Hp(50, 3), 11);
        assert!(!t.due(3, When::Hp(50, 3), 12, Some(40)));
        assert!(t.due(3, When::Hp(50, 3), 11 + 180, Some(40)));
        // `each`: once a fight, the count again in the next.
        assert!(!t.due(2, When::Each(1), 10, Some(100)));
        assert!(!t.due(2, When::Each(1), 69, Some(100)));
        assert!(t.due(2, When::Each(1), 70, Some(100)));
        t.fire(2, When::Each(1), 70);
        assert!(!t.due(2, When::Each(1), 200, Some(100)));
        assert!(!t.due(2, When::Each(1), 201, None));
        assert!(!t.due(2, When::Each(1), 300, Some(100)));
        assert!(!t.due(2, When::Each(1), 359, Some(100)));
        assert!(t.due(2, When::Each(1), 360, Some(100)));
        // `idle`: from its drawn tick, only out of a fight.
        assert!(!t.due(4, When::Idle(5, 5), 299, None));
        assert!(!t.due(4, When::Idle(5, 5), 300, Some(100)));
        assert!(t.due(4, When::Idle(5, 5), 300, None));
    }

    #[test]
    fn an_idle_draw_lies_in_its_span() {
        for seed in 0..64 {
            let mut t = Timers::open([When::Idle(600, 1200)], seed);
            let first = (0..1300 * SECOND).find(|c| t.due(0, When::Idle(600, 1200), *c, None));
            let first = first.unwrap();
            assert!((600 * SECOND..=1200 * SECOND).contains(&first), "{first}");
        }
    }
}
