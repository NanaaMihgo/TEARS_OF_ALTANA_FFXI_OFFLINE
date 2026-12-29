//! re799: job points in the authority.
//!
//! - **Earning.** [`award`] pays a won fight's capacity points to the main
//!   job at level 99 with the Job Breaker (retail merits active), after the
//!   Settings experience rate, as LandSandBoat's AddCapacityPoints does.
//! - **Commands.** `JobPoint` raises one type of one job by a rank; the menu
//!   needs the Job Breaker (LandSandBoat sends the job point data only to its
//!   holders). `TakeBack` returns a rank of a type without a rule.
//! - **Effects.** The consumers read `merits.job_points` directly
//!   (`job_points::Ledger::value_of` and `gift_bonus`), for the main job at
//!   level 99 only.
use super::*;
use crate::job_points as jp;

impl Authority {
    /// The job point menu's raise.
    pub(super) fn job_point(&mut self, intent: jp::Intent) -> Result<bool, String> {
        let s = self.state.as_mut();
        match intent {
            jp::Intent::Raise { job, index } => {
                let i = usize::from(index);
                if s.job_point_blocker(job, i).is_some() {
                    return Ok(false);
                }
                let mut ledger = s.merits.job_points;
                ledger.raise(job, i)?;
                s.merits.job_points = ledger;
                s.battle.push(
                    s.clock.ticks(),
                    crate::battle::Kind::JobPointRaised {
                        job,
                        index,
                        rank: ledger.rank(job, i),
                    },
                );
            }
            jp::Intent::TakeBack { job, index } => {
                let mut ledger = s.merits.job_points;
                if !s.merits.retail.active()
                    || !s.key_items.has(crate::key_items::KeyItem::JobBreaker)
                    || ledger.take_back(job, index.into()).is_err()
                {
                    return Ok(false);
                }
                s.merits.job_points = ledger;
            }
        }
        Ok(true)
    }
}

impl State {
    /// Why the job point menu cannot raise this type now.
    pub fn job_point_blocker(&self, job: crate::jobs::Job, index: usize) -> Option<&'static str> {
        if !self.merits.retail.active() {
            return Some("Retail job points are not active");
        }
        jp::raise_blocker(self.merits.job_points, self.key_items, job, index)
    }
}

/// re799: a won fight's capacity points (nothing below main level 99,
/// without the Job Breaker, or for a creature below level 99).
pub(super) fn award(s: &mut State, round: crate::practice::Round) {
    award_at(s, crate::melee_skills::foe_level(round));
}

/// [`award`] for a creature fighting at `level`; returns the capacity
/// points paid.
pub(super) fn award_at(s: &mut State, level: u8) -> u32 {
    if !s.merits.retail.active() || !jp::earns_capacity(s.career, s.key_items) {
        return 0;
    }
    let Some(job) = s.career.main() else {
        return 0;
    };
    let base = s.merits.job_points.fight_capacity(level, s.career);
    let base = s.item_uses.earn(crate::item_uses::Points::Capacity, base);
    let amount = s.session_rules.experience(base);
    let more = s.gear(crate::gear_mods::Mod::Capacity).clamp(0, 200) as u32
        + crate::rhapsodies::capacity_percent(&s.quest_log);
    let amount = amount + amount * more / 100;
    if amount == 0 {
        return 0;
    }
    let link = s.job_kit.capacity.capacity(level);
    let amount = amount * link.percent / 100;
    let gained = s.merits.job_points.add_capacity(job, amount);
    s.battle.push(
        s.clock.ticks(),
        crate::battle::Kind::CapacityPoints {
            points: amount,
            job_point_total: (gained > 0).then_some(s.merits.job_points.points(job)),
            chain: link.number,
        },
    );
    amount
}
