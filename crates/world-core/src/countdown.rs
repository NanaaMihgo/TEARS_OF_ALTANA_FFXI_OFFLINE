//! The time left of the timed content the character is inside, for the
//! interface's countdown window. Read from the state only: every limit
//! here is kept and enforced by its own module; nothing is saved.
//!
//! The original client shows a countdown while a battlefield's time limit
//! runs: LandSandBoat sends it for every battlefield that shows its timer
//! (the default), on entry and whenever the limit changes, and clears it
//! when the battlefield ends. Battlefields here are the orb battlefields
//! (BCNM/KSNM, [`crate::bcnm`]), the mission battlefields
//! ([`crate::battlefield`], the formation fights of [`crate::battle_group`],
//! the quest and mission battles of [`crate::instance_battles`], A
//! Crystalline Prophecy's ([`crate::acp`]), Wings of the Goddess mission
//! 7's ([`crate::wotg`])), Maat's and the Puppetmaster's limit break trials
//! and Limbus ([`crate::limbus_sectors`], a battlefield to LandSandBoat).
//! ENGINE: the countdown also shows the hour of Dynamis and the limits of
//! Assault and Nyzul Isle, which the rules reference tells by messages
//! only.
use crate::authority::State;

/// Ticks a second (the host's 60 Hz).
pub const SECOND: u32 = 60;
/// Seconds left under which the client warns (red, pulsing): its value
/// when the server sends none, as LandSandBoat never does.
pub const WARNING: u32 = 60;

/// Which content the time limit belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Battlefield,
    Limbus,
    Assault,
    Nyzul,
    Dynamis,
}

impl Kind {
    /// ENGINE-AUTHORED: the name the engine shows beside the time (the
    /// client shows only an hourglass).
    pub fn label(self) -> &'static str {
        match self {
            Self::Battlefield => "Battlefield",
            Self::Limbus => "Limbus",
            Self::Assault => "Assault",
            Self::Nyzul => "Nyzul Isle",
            Self::Dynamis => "Dynamis",
        }
    }
}

/// The time left of one timed content.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Countdown {
    pub kind: Kind,
    /// Ticks left (60 Hz).
    pub left: u32,
    /// The time limit (ticks), at least `left` (an extension raises it).
    pub limit: u32,
    /// Objective progress the content keeps: monsters (or targets)
    /// defeated and how many must fall.
    pub defeated: Option<(u32, u32)>,
}

impl Countdown {
    fn new(kind: Kind, left: u32, limit: u32, defeated: Option<(u32, u32)>) -> Self {
        Self {
            kind,
            left,
            limit: limit.max(left),
            defeated,
        }
    }
    /// The seconds left, rounded up (the time shown).
    pub fn seconds(self) -> u32 {
        self.left.div_ceil(SECOND)
    }
    /// Under the warning: the client's red, pulsing time.
    pub fn warning(self) -> bool {
        self.left > 0 && self.seconds() < WARNING
    }
    /// Ticks since the shown second began (0..60): the client's pulse
    /// starts bright at each new second.
    pub fn into_second(self) -> u32 {
        (SECOND - self.left % SECOND) % SECOND
    }
}

impl State {
    /// The time left of the timed content the character is inside, while
    /// its limit still runs (`None` once it is won, lost or left).
    pub fn countdown(&self) -> Option<Countdown> {
        use Kind::*;
        let count = |n: usize| n as u32;
        if let Some(b) = self.orb_battle.filter(|b| b.open_fight()) {
            let f = b.definition();
            return Some(Countdown::new(
                Battlefield,
                b.remaining(),
                f.limit(),
                Some((count(b.defeats()), count(f.mobs.len()))),
            ));
        }
        if let Some((b, left)) = self.battlefields.active() {
            let all = count(b.opponents.len());
            let standing = count(self.battlefields.remaining().len());
            let defeated = (all > 0).then(|| (all.saturating_sub(standing), all));
            return Some(Countdown::new(Battlefield, left, b.limit, defeated));
        }
        if let Some((b, left)) = self
            .cop_battlefields
            .active()
            .or_else(|| self.aht_battlefields.active())
        {
            return Some(Countdown::new(Battlefield, left, b.limit, None));
        }
        if let Some(f) = self.wings_field {
            return Some(Countdown::new(
                Battlefield,
                f.remaining,
                crate::wotg::BATTLEFIELD_LIMIT,
                None,
            ));
        }
        if let Some(b) = self.instance_battle.filter(|b| !b.won() && !b.lost()) {
            return Some(Countdown::new(
                Battlefield,
                b.remaining(),
                crate::instance_battles::LIMIT,
                Some((count(b.defeats()), count(b.kind.spawns().count()))),
            ));
        }
        if let Some(f) = self.acp_fight.filter(|f| !f.ended) {
            return Some(Countdown::new(
                Battlefield,
                f.remaining(),
                crate::acp::FIGHT_MINUTES * 60 * SECOND,
                Some((count(f.defeats()), count(f.foe.ids().len()))),
            ));
        }
        if let Some(left) = self.battle_group.remaining_ticks().filter(|left| *left > 0) {
            let limit = self.battle_group.limit_ticks().unwrap_or(left);
            return Some(Countdown::new(Battlefield, left, limit, None));
        }
        if self.stars.in_trial() {
            let limit = crate::limit_break::stars::DEADLINE;
            let left = limit.saturating_sub(self.stars.elapsed());
            return Some(Countdown::new(Battlefield, left, limit, None));
        }
        let trial = self.puppetmaster_trial.progress;
        if trial.running() {
            let limit = crate::puppetmaster_trial::progress::DEADLINE;
            let left = limit.saturating_sub(trial.elapsed());
            return Some(Countdown::new(Battlefield, left, limit, None));
        }
        if let Some(run) = self.limbus_run.filter(|r| r.open_run()) {
            return Some(Countdown::new(
                Limbus,
                run.remaining(),
                run.definition().limit(),
                None,
            ));
        }
        if let Some(run) = self.assault_run.filter(|r| !r.done && !r.failed) {
            let (left, limit) = run.remaining()?;
            let need = run.definition().map_or(0, |m| u32::from(m.progress));
            let defeated = (need > 0).then(|| (run.progress().min(need), need));
            return Some(Countdown::new(Assault, left, limit, defeated));
        }
        if let Some(run) = self.nyzul_run.as_ref().filter(|r| !r.failed) {
            let (left, limit) = run.remaining();
            return Some(Countdown::new(Nyzul, left, limit, None));
        }
        if let Some(v) = self.dynamis_visit.filter(|v| v.begun && !v.expired) {
            let hour = crate::dynamis::MINUTES * 60 * SECOND;
            return Some(Countdown::new(Dynamis, v.ticks, hour, None));
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_warning_starts_under_a_minute_and_ends_at_zero() {
        let at = |left: u32| Countdown::new(Kind::Battlefield, left, 3600 * SECOND, None);
        assert!(!at(60 * SECOND + 1).warning());
        assert!(!at(60 * SECOND).warning());
        // "1:00" shown is not yet under the minute; "0:59" is.
        assert!(!at(59 * SECOND + 1).warning());
        assert!(at(59 * SECOND).warning());
        assert!(at(1).warning());
        assert!(!at(0).warning());
        assert_eq!(at(59 * SECOND + 1).seconds(), 60);
        // The pulse's phase restarts with each shown second.
        assert_eq!(at(10 * SECOND).into_second(), 0);
        assert_eq!(at(10 * SECOND - 1).into_second(), 1);
        assert_eq!(at(9 * SECOND + 1).into_second(), 59);
        // An extension past the limit raises the limit.
        assert_eq!(Countdown::new(Kind::Limbus, 90, 60, None).limit, 90);
    }

    fn state() -> State {
        let world = crate::collision::CollisionWorld::new([
            [[-40., 0., -40.], [40., 0., 40.], [40., 0., -40.]],
            [[-40., 0., -40.], [-40., 0., 40.], [40., 0., 40.]],
        ]);
        crate::authority::Authority::new(world, glam::Vec2::ZERO)
            .unwrap()
            .state()
            .clone()
    }

    /// `content` set up in a fresh state: its countdown's kind, then the
    /// countdown after `ticks` ticks of `tick` (the content's own clock),
    /// then none after `end`.
    fn runs(
        kind: Kind,
        set: impl Fn(&mut State),
        tick: impl Fn(&mut State),
        end: impl Fn(&mut State),
    ) -> Countdown {
        let mut s = state();
        assert_eq!(s.countdown(), None);
        set(&mut s);
        let first = s.countdown().unwrap_or_else(|| panic!("{kind:?}"));
        assert_eq!(first.kind, kind);
        assert!(first.left > 0 && first.left <= first.limit, "{first:?}");
        for _ in 0..90 {
            tick(&mut s);
        }
        let later = s.countdown().unwrap();
        assert_eq!(later.left + 90, first.left, "{kind:?}");
        assert!(
            (1..=2).contains(&(first.seconds() - later.seconds())),
            "{kind:?}"
        );
        end(&mut s);
        assert_eq!(s.countdown(), None, "{kind:?}");
        first
    }

    #[test]
    fn each_timed_content_counts_down_and_ends_with_it() {
        // Orb battlefields (BCNM/KSNM), with their monsters defeated.
        let fight = crate::bcnm::table()[0].clone();
        let c = runs(
            Kind::Battlefield,
            |s| s.orb_battle = Some(crate::bcnm::Battle::open(0)),
            |s| {
                let mut b = s.orb_battle.unwrap();
                b.tick();
                s.orb_battle = Some(b);
            },
            |s| {
                let mut b = s.orb_battle.unwrap();
                b.lose();
                s.orb_battle = Some(b);
            },
        );
        assert_eq!(c.limit, fight.limit());
        assert_eq!(c.defeated, Some((0, fight.mobs.len() as u32)));
        // Zilart, Promathia and Aht Urhgan mission battlefields.
        let c = runs(
            Kind::Battlefield,
            |s| assert!(s.battlefields.enter(0)),
            |s| assert_eq!(s.battlefields.tick(), None),
            |s| {
                s.battlefields
                    .resolve(crate::battlefield::Outcome::Lost)
                    .unwrap();
            },
        );
        assert_eq!(c.limit, crate::battlefield::ZILART[0].limit);
        runs(
            Kind::Battlefield,
            |s| assert!(s.cop_battlefields.enter(0)),
            |s| assert_eq!(s.cop_battlefields.tick(), None),
            |s| {
                s.cop_battlefields
                    .resolve(crate::battlefield::Outcome::Won)
                    .unwrap();
            },
        );
        runs(
            Kind::Battlefield,
            |s| assert!(s.aht_battlefields.enter(0)),
            |s| assert_eq!(s.aht_battlefields.tick(), None),
            |s| {
                s.aht_battlefields
                    .resolve(crate::battlefield::Outcome::Lost)
                    .unwrap();
            },
        );
        // Wings of the Goddess mission 7's battlefield.
        runs(
            Kind::Battlefield,
            |s| s.wings_field = Some(crate::wotg::Field::open()),
            |s| {
                let mut f = s.wings_field.unwrap();
                assert!(!f.tick());
                s.wings_field = Some(f);
            },
            |s| s.wings_field = None,
        );
        // Quest and mission battles.
        let c = runs(
            Kind::Battlefield,
            |s| {
                s.instance_battle = Some(crate::instance_battles::Battle::open(
                    crate::instance_battles::Kind::Light,
                ))
            },
            |s| {
                let mut b = s.instance_battle.unwrap();
                assert!(!b.tick());
                s.instance_battle = Some(b);
            },
            |s| {
                let mut b = s.instance_battle.unwrap();
                b.credit();
                s.instance_battle = Some(b);
            },
        );
        assert_eq!(c.limit, crate::instance_battles::LIMIT);
        assert!(c.defeated.is_some_and(|(d, n)| d == 0 && n > 0));
        // A Crystalline Prophecy's fights.
        runs(
            Kind::Battlefield,
            |s| s.acp_fight = Some(crate::acp::Fight::new(crate::acp::Foe::Beastmen)),
            |s| {
                let mut f = s.acp_fight.unwrap();
                assert!(!f.tick());
                s.acp_fight = Some(f);
            },
            |s| {
                let mut f = s.acp_fight.unwrap();
                f.lose();
                s.acp_fight = Some(f);
            },
        );
        // Limbus.
        let c = runs(
            Kind::Limbus,
            |s| s.limbus_run = crate::limbus_sectors::Run::open(0, 7),
            |s| {
                let mut r = s.limbus_run.unwrap();
                r.tick();
                s.limbus_run = Some(r);
            },
            |s| {
                let mut r = s.limbus_run.unwrap();
                r.fall().unwrap();
                s.limbus_run = Some(r);
            },
        );
        assert_eq!(c.limit, crate::limbus_sectors::sectors()[0].limit());
        // Assault, with its objective's progress.
        let mission = crate::assault::tables()
            .missions
            .iter()
            .find(|m| m.progress > 0)
            .unwrap();
        let c = runs(
            Kind::Assault,
            |s| s.assault_run = Some(crate::assault::Run::open(mission.id)),
            |s| {
                let mut r = s.assault_run.unwrap();
                r.tick(false);
                s.assault_run = Some(r);
            },
            |s| {
                let mut r = s.assault_run.unwrap();
                assert!(r.fail());
                s.assault_run = Some(r);
            },
        );
        assert_eq!(c.limit, mission.limit());
        assert_eq!(c.defeated, Some((0, u32::from(mission.progress))));
        // Nyzul Isle.
        runs(
            Kind::Nyzul,
            |s| s.nyzul_run = Some(crate::nyzul::Run::open(3)),
            |s| {
                let mut r = s.nyzul_run.clone().unwrap();
                r.tick(false);
                s.nyzul_run = Some(r);
            },
            |s| {
                let mut r = s.nyzul_run.clone().unwrap();
                r.failed = true;
                s.nyzul_run = Some(r);
            },
        );
        // Dynamis: the hour from arrival.
        let c = runs(
            Kind::Dynamis,
            |s| {
                let mut v = crate::dynamis::Visit::enter(185);
                v.tick();
                s.dynamis_visit = Some(v);
            },
            |s| {
                let mut v = s.dynamis_visit.unwrap();
                v.tick();
                s.dynamis_visit = Some(v);
            },
            |s| s.dynamis_visit = None,
        );
        assert_eq!(c.left, crate::dynamis::MINUTES * 60 * SECOND);
    }

    /// The time runs out to the end: the last tick ends the countdown with
    /// the battlefield (no "0:00" left standing).
    #[test]
    fn the_countdown_ends_when_the_time_runs_out() {
        let mut s = state();
        assert!(s.battlefields.enter(0));
        let limit = crate::battlefield::ZILART[0].limit;
        for k in 1..limit {
            assert_eq!(s.battlefields.tick(), None);
            if k % 3600 == 0 || k + 2 >= limit {
                assert_eq!(s.countdown().unwrap().left, limit - k);
            }
        }
        assert_eq!(s.countdown().unwrap().seconds(), 1);
        assert!(s.countdown().unwrap().warning());
        assert!(s.battlefields.tick().is_some());
        assert_eq!(s.countdown(), None);
    }
}
