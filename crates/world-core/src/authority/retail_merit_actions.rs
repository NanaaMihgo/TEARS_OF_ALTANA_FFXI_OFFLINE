//! re794: retail merits in the authority.
//!
//! - **Adoption.** A host that owns retail merits (`with_retail_merits`)
//!   converts every created or restored character once: the authored pool
//!   and every authored spend (the general and Group-1 categories, the
//!   group-2 ability rows, the per-job merit books, the six authored merit
//!   weapon skills) are refunded into the retail stock, one merit point per
//!   authored point, with authored partial EXP kept as limit points; what the
//!   stock cannot hold is owed and flows in as points are spent. The authored
//!   spell rows (Dia III ... Blind II) stay learned: LandSandBoat teaches
//!   those spells at job level 75, not by merit. A career whose limit is
//!   already past 75 gets the Limit Breaker it would have needed.
//! - **Projection.** The engine's existing merit consumers read their own
//!   books; once retail merits are active those books mirror the retail
//!   ranks ([`project`]) instead of being spent, so every combat effect they
//!   carried keeps its consumer.
//! - **Commands.** `RetailMerit` raises, lowers and switches limit mode;
//!   every authored spend and respec is refused.
//! - **Earning.** [`award`] turns a victory's EXP into limit points.
use super::*;
use crate::retail_merits as rm;

/// What one adoption changed (`None` when the character was already retail).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Adoption {
    /// Merit points refunded from authored spends and the authored pool.
    pub refunded: u32,
    /// Authored partial EXP kept as limit points.
    pub limit: u32,
    pub limit_breaker: bool,
}

impl Authority {
    /// Trusted capability: retail merits own every character's merits. Set
    /// before creation or restore, like the content policies.
    pub fn with_retail_merits(mut self, available: bool) -> Result<Self, String> {
        if self.state.career.main().is_some() {
            return Err("Configure retail merits before creation or restore".into());
        }
        rm::validate_definition()?;
        self.state.retail_merits_available = available;
        if available {
            adopt(self.state.as_mut());
        }
        Ok(self)
    }
    /// The merit menu's raise, lower and limit-mode switch.
    pub(super) fn retail_merit(&mut self, intent: rm::Intent) -> Result<bool, String> {
        let s = self.state.as_mut();
        if !s.merits.retail.active() {
            return Ok(false);
        }
        let mut ledger = s.merits.retail;
        match intent {
            rm::Intent::Raise(i) => {
                if ledger.raise_blocker(usize::from(i)).is_some() {
                    return Ok(false);
                }
                ledger.raise(usize::from(i))?;
            }
            rm::Intent::Lower(i) => {
                if ledger.lower(usize::from(i)).is_err() {
                    return Ok(false);
                }
            }
            rm::Intent::LimitMode(on) => {
                if ledger.limit_mode() == on
                    || on && !rm::limit_mode_available(s.career, s.key_items)
                {
                    return Ok(false);
                }
                ledger.set_limit_mode(on);
            }
        }
        s.merits.retail = ledger;
        project(s);
        Ok(true)
    }
}

impl State {
    /// Why the merit menu cannot switch limit mode on now.
    pub fn limit_mode_blocker(&self) -> Option<&'static str> {
        rm::limit_mode_blocker(self.career, self.key_items, self.merits.retail)
    }
}

/// The authored merit spends and respecs retail merits retire.
pub(super) fn authored(c: Command) -> bool {
    match c {
        Command::SpendMerit(row) => row.retail_key().is_some(),
        Command::LearnWeaponSkill(id) => crate::merit_weapon_skills::index(id).is_some(),
        Command::SpendBardMerit(_)
        | Command::RespecBardMerits
        | Command::SpendPuppetmasterMerit(_)
        | Command::RespecPuppetmasterMerits
        | Command::SpendSummonerMerit(_)
        | Command::RespecSummonerMerits
        | Command::SpendNinjaMerit(_)
        | Command::RespecNinjaMerits
        | Command::SpendBlueMerit(_)
        | Command::RespecBlueMerits
        | Command::SpendCorsairMerit(_)
        | Command::RespecCorsairMerits
        | Command::SpendDancerMerit(_)
        | Command::RespecDancerMerits
        | Command::SpendScholarMerit(_)
        | Command::RespecScholarMerits
        | Command::SpendGeneralStrengthMerit
        | Command::SpendGeneralVitalityMerit
        | Command::SpendGeneralDexterityMerit
        | Command::SpendGeneralAgilityMerit
        | Command::SpendGeneralIntelligenceMerit
        | Command::SpendGeneralMindMerit
        | Command::SpendGeneralCharismaMerit
        | Command::SpendGroup1EvasionMerit
        | Command::SpendGroup1HpMerit
        | Command::SpendGroup1MpMerit
        | Command::SpendGroup1EnhancingMerit
        | Command::SpendGroup1EnfeeblingMerit
        | Command::SpendGroup1ElementalMerit
        | Command::SpendGroup1HealingMerit
        | Command::SpendGroup1DivineMerit
        | Command::RespecGroup1Merits
        | Command::RespecGeneralMerits
        | Command::RespecMerits
        | Command::SpendPaladinMerit(_)
        | Command::RespecPaladinMerits
        | Command::SpendRangerMerit(_)
        | Command::RespecRangerMerits
        | Command::SpendBeastmasterMerit(_)
        | Command::RespecBeastmasterMerits
        | Command::SpendDragoonMerit(_)
        | Command::RespecDragoonMerits
        | Command::SpendSamuraiMerit(_)
        | Command::RespecSamuraiMerits
        | Command::SpendDarkKnightMerit(_)
        | Command::RespecDarkKnightMerits => true,
        _ => false,
    }
}

/// Convert an authored character to retail merits (idempotent). Returns
/// what changed, or `None` when it was already retail.
pub fn adopt(s: &mut State) -> Option<Adoption> {
    if s.merits.retail.active() {
        project(s);
        return None;
    }
    let (refunded, partial) = crate::retail_merit_books::retire(crate::retail_books!(s));
    let mut ledger = s.merits.retail;
    ledger.grant_points(refunded);
    ledger.add_limit(partial);
    s.merits.retail = ledger;
    // A limit already past 75 passed New Worlds Await, which needs it.
    let past = crate::job_content::rules_for(s.career).is_ok_and(|r| r.level_cap() > 75);
    let limit_breaker = past && s.key_items.grant(crate::key_items::KeyItem::LimitBreaker);
    project(s);
    Some(Adoption {
        refunded,
        limit: partial,
        limit_breaker,
    })
}

/// Mirror the retail ranks onto the engine's merit books.
pub fn project(s: &mut State) {
    crate::retail_merit_books::project(crate::retail_books!(s));
}

/// re794: a victory's EXP with retail merits active. Returns `Some((limit
/// points, merit points gained))` when it became limit points; `None` when it
/// is ordinary EXP (the caller awards it; EXP past the bank is lost, as in
/// retail).
pub(super) fn award(s: &mut State, amount: u32, rules: &crate::jobs::Rules) -> Option<(u32, u8)> {
    if !rm::earns_limit(s.career, rules, s.merits.retail) {
        return None;
    }
    let gained = s.merits.retail.add_limit(amount);
    Some((amount, gained))
}
